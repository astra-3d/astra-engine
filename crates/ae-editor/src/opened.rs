//! A file that is open in a panel: it is read, changed, undone, and written by itself.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, batch, effect, signal, untrack};
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, TimerId, Widget,
};
use astra::widgets::{NumberField, TextCache, TextField, Toggle};
use astra::{Key, Rect};

use crate::panel::Desk;
use crate::{kit, rows};

/// Changes of the same thing that come faster than this are one step to undo.
const TOGETHER: Duration = Duration::from_millis(900);
/// Steps that can be undone.
const STEPS: usize = 200;
/// How often it looks at the file.
const LOOK: Duration = Duration::from_millis(250);

/// Something that is a file of text.
pub trait Saved: Clone + PartialEq + Default + 'static {
    /// The text of the file.
    fn text(&self) -> String;
    /// What is in a text.
    ///
    /// # Errors
    ///
    /// Says what is wrong with it.
    fn read(text: &str) -> Result<Self, String>;
}

/// The file that is open in a [`Panel`](crate::Panel). Copies are the same one.
///
/// [`element`](Self::element) opens what [`Desk::file`] says, and writes what was changed a
/// moment later. If something else changes the file, it is read again.
pub struct Opened<T: Saved> {
    desk: Desk,
    path: Signal<Option<String>>,
    value: Signal<Rc<T>>,
    undo: Signal<Vec<Rc<T>>>,
    redo: Signal<Vec<Rc<T>>>,
    /// What was changed last, and when.
    last: Signal<Option<(String, Instant)>>,
    /// The text of the file, as it was read or written last.
    written: Signal<String>,
    /// Whether something is dragged, and has changed already.
    held: Signal<Option<bool>>,
}

impl<T: Saved> Clone for Opened<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Saved> Copy for Opened<T> {}

impl<T: Saved> Opened<T> {
    /// Nothing is open yet.
    pub fn new(desk: Desk) -> Self {
        Self {
            desk,
            path: signal(None),
            value: signal(Rc::default()),
            undo: signal(Vec::new()),
            redo: signal(Vec::new()),
            last: signal(None),
            written: signal(String::new()),
            held: signal(None),
        }
    }

    /// The path of the file in the project. It is followed.
    pub fn path(self) -> Option<String> {
        self.path.get()
    }

    /// What is in it. It is followed.
    pub fn get(self) -> Rc<T> {
        self.value.get()
    }

    /// Asks something about it. It is followed.
    pub fn with<R>(self, ask: impl FnOnce(&T) -> R) -> R {
        self.value.with(|v| ask(v))
    }

    /// Makes a new file with a name that is still free, such as `films/film 2.afilm`, and opens
    /// it.
    pub fn create(self, folder: &str, name: &str, ending: &'static str, value: &T) {
        let files = untrack(|| self.desk.files(&[ending]));
        let path = |i: usize| match i {
            1 => format!("{folder}/{name}.{ending}"),
            i => format!("{folder}/{name} {i}.{ending}"),
        };
        let free = (1..).map(path).find(|p| !files.contains(p));
        let path = free.unwrap_or_default();
        match self.desk.write(&path, &(value.text() + "\n")) {
            Ok(()) => self.desk.open(Some(&path)),
            Err(e) => self.desk.tell(format!("{path} could not be written: {e}")),
        }
    }

    /// Changes it. Changes with the same key that follow each other are one step to undo; an
    /// empty key is always a step of its own.
    pub fn edit(self, key: &str, change: impl FnOnce(&mut T)) {
        let mut value = (*self.value.get_untracked()).clone();
        change(&mut value);
        self.put(value, key);
    }

    /// A signal that is always what the file says, and changes it when it is set. None if the file
    /// has nothing like it. `key` says what is changed, so that dragging is one step to undo.
    pub fn bind<V: Clone + PartialEq + 'static>(
        self,
        key: impl Into<String>,
        read: impl Fn(&T) -> Option<V> + 'static,
        write: impl Fn(&mut T, V) + 'static,
    ) -> Option<Signal<V>> {
        let key = key.into();
        let now = Rc::new(move || self.with(|v| read(v)));
        let value = signal(untrack(|| now())?);
        let seen = Rc::clone(&now);
        effect(move || {
            if let Some(now) = seen() {
                untrack(|| value.set_if_changed(now));
            }
        });
        effect(move || {
            let new = value.get();
            untrack(|| {
                if now().is_some_and(|now| now != new) {
                    self.edit(&key, |v| write(v, new));
                }
            });
        });
        Some(value)
    }

    /// A field for a number. None if the file has nothing like it.
    pub fn number(
        self,
        name: impl Into<String>,
        [low, high]: [f64; 2],
        unit: &'static str,
        read: impl Fn(&T) -> Option<f32> + 'static,
        write: impl Fn(&mut T, f32) + 'static,
    ) -> Option<Element> {
        let name = name.into();
        // Without the noise of the last digits, and the sign of a zero.
        let round = |v: f32| (f64::from(v) * 1000.).round() / 1000. + 0.;
        let value = self.bind(
            name.clone(),
            move |v| read(v).map(round),
            move |v, new: f64| write(v, new as f32),
        )?;
        let field = NumberField::new(name, value, low..=high);
        Some(field.precision(2).unlabelled().unit(unit).into())
    }

    /// A switch.
    pub fn switch(
        self,
        name: impl Into<String>,
        read: impl Fn(&T) -> Option<bool> + 'static,
        write: impl Fn(&mut T, bool) + 'static,
    ) -> Option<Element> {
        let value = self.bind("", read, write)?;
        Some(Toggle::new(value).named(name.into()).into())
    }

    /// A field for a text.
    pub fn line(
        self,
        name: impl Into<String>,
        read: impl Fn(&T) -> Option<String> + 'static,
        write: impl Fn(&mut T, String) + 'static,
    ) -> Option<Element> {
        let name = name.into();
        let value = self.bind(name.clone(), read, write)?;
        Some(TextField::new(value).named(name).into())
    }

    /// One of several texts. If the file has another one, it is offered too. `none` is what is
    /// said for an empty one.
    pub fn one_of(
        self,
        name: &'static str,
        mut all: Vec<String>,
        none: &str,
        read: impl Fn(&T) -> Option<String> + 'static,
        write: impl Fn(&mut T, String) + 'static,
    ) -> Option<Element> {
        let now = untrack(|| self.with(|v| read(v)))?;
        if !all.contains(&now) {
            all.push(now);
        }
        let all: Rc<[String]> = all.into();
        let shown = all.iter().map(|n| if n.is_empty() { none } else { n });
        let shown: Vec<&str> = shown.collect();
        let known = Rc::clone(&all);
        let own = Rc::clone(&all);
        let index = self.bind(
            "",
            move |v| read(v).and_then(|now| known.iter().position(|n| *n == now)),
            move |v, i: usize| {
                if let Some(name) = own.get(i) {
                    write(v, name.clone());
                }
            },
        )?;
        Some(kit::choice(name, &shown, index))
    }

    /// Changes from now on are one step to undo, however long they take, until it is called
    /// with false. That is for dragging.
    pub fn hold(self, holds: bool) {
        self.held.set(holds.then_some(false));
    }

    fn put(self, value: T, key: &str) {
        let old = self.value.get_untracked();
        if self.path.get_untracked().is_none() || *old == value {
            return;
        }
        let now = Instant::now();
        let last = self.last.get_untracked();
        let held = self.held.get_untracked();
        if held.is_some() {
            self.held.set(Some(true));
        }
        let is_soon =
            last.is_some_and(|(k, when)| !key.is_empty() && k == key && now - when < TOGETHER);
        let goes_on = held.unwrap_or(is_soon);
        batch(|| {
            if !goes_on {
                self.undo.update(|u| {
                    u.push(old);
                    if u.len() > STEPS {
                        u.remove(0);
                    }
                });
            }
            self.redo.update(Vec::clear);
            self.last.set(Some((key.into(), now)));
            self.value.set(Rc::new(value));
        });
    }

    /// One step back, or forwards again.
    pub fn step(self, is_back: bool) {
        let (from, to) = if is_back {
            (self.undo, self.redo)
        } else {
            (self.redo, self.undo)
        };
        let next = Cell::new(None);
        batch(|| {
            if from.with(Vec::is_empty) {
                return;
            }
            from.update(|all| next.set(all.pop()));
            if let Some(value) = next.take() {
                to.update(|all| all.push(self.value.get_untracked()));
                self.last.set(Some((String::new(), Instant::now())));
                self.value.set(value);
            }
        });
    }

    /// Opens what the desk says, if it is another file. True if it is.
    fn follow(self) -> bool {
        let path = untrack(|| self.desk.file());
        if path == self.path.get_untracked() {
            return false;
        }
        self.save();
        let (mut path, mut text, mut value) = (path, String::new(), T::default());
        if let Some(name) = path.clone() {
            let read = std::fs::read_to_string(self.desk.folder().join(&name));
            let read = read.map_err(|e| e.to_string());
            match read.and_then(|text| Ok((T::read(&text)?, text))) {
                Ok(it) => (value, text) = it,
                Err(e) => {
                    self.desk.complain(format!("{name}: {e}"));
                    self.desk.tell(format!("{name} cannot be opened"));
                    // It must not be written over.
                    self.desk.open(None);
                    path = None;
                }
            }
        }
        batch(|| {
            self.path.set(path);
            self.written.set(text);
            self.undo.set(Vec::new());
            self.redo.set(Vec::new());
            self.last.set(None);
            self.value.set(Rc::new(value));
        });
        true
    }

    /// Reads the file again if something else has changed it.
    fn look_again(self) {
        let Some(path) = self.path.get_untracked() else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(self.desk.folder().join(&path)) else {
            return;
        };
        if self.written.with(|w| *w == text) {
            return;
        }
        // Somebody may be in the middle of writing it.
        let Ok(value) = T::read(&text) else {
            return;
        };
        self.written.set(text);
        self.put(value, "");
        self.desk
            .tell(format!("{path} was changed elsewhere and read again"));
    }

    /// Writes what is not in the file yet.
    pub fn save(self) {
        let Some(path) = self.path.get_untracked() else {
            return;
        };
        let text = untrack(|| self.value.with(|v| v.text())) + "\n";
        let saved = untrack(|| self.written.with(|w| T::read(w)));
        let saved = saved.map(|v| v.text() + "\n");
        if saved.is_ok_and(|saved| saved == text) {
            return;
        }
        if let Err(e) = self.desk.write(&path, &text) {
            self.desk.tell(format!("{path} could not be written"));
            self.desk.complain(format!("{path}: {e}"));
        }
        // Also after a mistake, so that it is not tried again and again.
        self.written.set(text);
    }

    /// Whether nothing has been changed for a moment.
    fn is_calm(self) -> bool {
        let last = self.last.get_untracked();
        last.is_none_or(|(_, when)| when.elapsed() > Duration::from_millis(300))
    }

    /// The whole panel: a bar, and below it a body that is only there while a file is open.
    /// `changed` is called when another file was opened, and `hint` is said without one.
    pub fn element(
        self,
        bar: Element,
        body: Element,
        hint: &'static str,
        changed: impl Fn() + 'static,
    ) -> Element {
        let keeper = Keeper {
            open: self,
            changed: Box::new(changed),
            hint,
            timer: None,
            rounds: 0,
            text: TextCache::default(),
        };
        Element::new(keeper).children([bar, body])
    }
}

/// How high the bar at the top is.
const BAR: f32 = 34.;

struct Keeper<T: Saved> {
    open: Opened<T>,
    changed: Box<dyn Fn()>,
    hint: &'static str,
    timer: Option<TimerId>,
    rounds: u32,
    text: TextCache,
}

impl<T: Saved> Widget for Keeper<T> {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, Rect::from_xywh(r.x(), r.y(), r.width(), BAR));
        let is_open = self.open.path.with(Option::is_some);
        let below = Rect::new(r.x(), r.y() + BAR, r.max.x, r.max.y);
        cx.place_child(1, if is_open { below } else { Rect::ZERO });
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
        if self.open.desk.file() != self.open.path.get() || self.timer.is_none() {
            cx.request_animation();
        }
        if self.open.path.with(Option::is_none) {
            let left = r.center().x - kit::width(self.hint) / 2.;
            let room = [left.max(r.x()), r.max.x];
            let middle = r.center().y;
            rows::line(cx, &mut self.text, self.hint, room, middle, kit::LABEL);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::AnimationFrame { .. } => {
                if self.open.follow() {
                    (self.changed)();
                }
                if self.timer.is_none() {
                    self.timer = Some(cx.start_timer(LOOK));
                }
            }
            Event::Timer(timer) if self.timer == Some(*timer) => {
                self.timer = Some(cx.start_timer(LOOK));
                self.rounds = self.rounds.wrapping_add(1);
                if self.open.is_calm() {
                    self.open.save();
                    if self.rounds.is_multiple_of(4) && !cx.rect().is_empty() {
                        self.open.look_again();
                    }
                }
            }
            Event::WindowFocusLost => {
                self.open.save();
                return Propagation::Continue;
            }
            Event::Key(k)
                if k.pressed
                    && k.modifiers.command()
                    && matches!(&k.key, Key::Character(c) if c.eq_ignore_ascii_case("z")) =>
            {
                self.open.step(!k.modifiers.shift);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

impl<T: Saved> Drop for Keeper<T> {
    fn drop(&mut self) {
        // The window may be closed before the timer.
        if self.open.value.is_alive() {
            self.open.save();
        }
    }
}
