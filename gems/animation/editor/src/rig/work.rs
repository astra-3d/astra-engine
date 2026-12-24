//! The clip that is open, and everything that the parts of the panel share.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ae_editor::astra::reactive::{Signal, batch, effect, signal, untrack};
use ae_editor::timeline::{self, Act, Form, Item, Line, Sheet};
use ae_editor::{Desk, Opened, Preview, Saved, kit};
use ae_gem_animation::{Animator, Clip, Face, Figure, How, Motions, Spot, handle};
use astra_engine_client::math::Quat;
use astra_engine_client::prelude::{Vec3, World};
use astra_engine_client::scene::{Meshes, ObjectId, Value};

use super::edit::{self, Control, Mark};
use crate::tried;

/// A clip as the file of a panel.
#[derive(Clone, PartialEq, Default)]
pub struct Doc(pub Clip);

impl Saved for Doc {
    fn text(&self) -> String {
        self.0.to_text()
    }
    fn read(text: &str) -> Result<Self, String> {
        Clip::from_text(text).map(Self).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    Turn,
}

/// Copies are the same one.
#[derive(Clone, Copy)]
pub struct Work {
    pub open: Opened<Doc>,
    pub desk: Desk,
    pub preview: Signal<Preview>,
    pub sheet: Sheet,
    /// The model that is shown, with its movements.
    pub motions: Signal<Option<Arc<Motions>>>,
    /// Its joints as they are seen, seen from the model.
    pub spots: Signal<Rc<Vec<Spot>>>,
    pub tool: Signal<Tool>,
    pub plays: Signal<bool>,
    /// Keys go along when the clip gets longer or shorter.
    pub stretch: Signal<bool>,
    pub trouble: Signal<Option<String>>,
    /// The clip before something was dragged on the timeline, and what was chosen.
    grabbed: Signal<Option<(Rc<Doc>, BTreeSet<Mark>)>>,
    /// Keys that were copied, and the clip that they are from.
    copied: Signal<Option<(Rc<Doc>, BTreeSet<Mark>)>>,
}

impl Work {
    pub fn new(desk: Desk) -> Self {
        let work = Self {
            open: Opened::new(desk),
            desk,
            preview: signal(tried::preview(desk)),
            sheet: Sheet::default(),
            motions: signal(None),
            spots: signal(Rc::default()),
            tool: signal(Tool::Turn),
            plays: signal(false),
            stretch: signal(false),
            trouble: signal(None),
            grabbed: signal(None),
            copied: signal(None),
        };
        // Another model.
        let mut shown = None;
        effect(move || {
            let model = work.open.with(|d| d.0.model.clone());
            if shown.as_ref() != Some(&model) {
                untrack(|| work.show_model(&model));
                shown = Some(model);
            }
        });
        // Another pose.
        effect(move || {
            let _ = (work.open.get(), work.motions.get(), work.sheet.time.get());
            untrack(|| work.pose());
        });
        work
    }

    /// Called when another file was opened.
    pub fn begin(self) {
        batch(|| {
            self.sheet.reset();
            self.plays.set(false);
        });
    }

    fn show_model(self, model: &str) {
        let motions = (!model.is_empty()).then(|| {
            let read = Motions::read(self.desk.folder().join(model));
            read.map_err(|e| self.desk.complain(format!("{model}: {e}")))
        });
        let motions = motions.and_then(Result::ok).map(Arc::new);
        let preview = self.preview.get_untracked();
        let path = (!model.is_empty()).then_some(model);
        preview.show(tried::still(path));
        // Until its character is there.
        preview.run(true);
        self.motions.set(motions);
    }

    /// The control that is chosen, followed.
    pub fn control(self) -> Option<Control> {
        self.sheet.line.get().and_then(|id| Control::from_id(&id))
    }

    pub fn choose(self, control: &Control) {
        self.sheet.line.set_if_changed(Some(control.id()));
    }

    pub fn seconds(self) -> f32 {
        self.open.with(|d| d.0.seconds)
    }

    /// Changes the clip, see [`Opened::edit`].
    pub fn edit(self, key: &str, change: impl FnOnce(&mut Clip)) {
        self.open.edit(key, |doc| change(&mut doc.0));
    }

    /// Finds out how everything is at this time, and shows it.
    fn pose(self) {
        let (doc, time) = (self.open.get(), self.sheet.time.get());
        let Some(motions) = self.motions.get() else {
            self.spots.set(Rc::default());
            self.trouble.set_if_changed(None);
            return;
        };
        let (mut pose, mut shapes) = (Vec::new(), Vec::new());
        let trouble = match doc.0.rig(&motions) {
            Ok(rig) => {
                rig.pose(time, &mut pose);
                rig.shapes(time, &mut shapes);
                None
            }
            Err(e) => {
                pose.extend(motions.joints.iter().map(|j| j.rest));
                shapes.resize(motions.shapes.len(), 0.0);
                Some(e.to_string())
            }
        };
        let preview = self.preview.get();
        let is_there = preview.world(|world| hold(world, &motions, &pose, &shapes));
        motions.stand(&mut pose);
        batch(|| {
            self.trouble.set_if_changed(trouble);
            self.spots.set(Rc::new(pose));
        });
        if is_there == Some(true) && !preview.runs() {
            // What is seen lies between the last two ticks.
            let ticks = if self.plays.get() { 1 } else { 2 };
            for _ in 0..ticks {
                preview.advance(Duration::from_millis(17));
            }
        }
    }

    /// Called after each step of the preview, which goes on by itself only until its character
    /// is there.
    pub fn watch(self, preview: &Preview) {
        let has_model = self.motions.with(Option::is_some);
        let is_there = preview.world(|world| {
            let entity = tried::character(world)?;
            world.get::<Animator>(entity).map(|_| ())
        });
        if !has_model || is_there == Some(Some(())) {
            preview.run(false);
            if let Some(motions) = self.motions.get_untracked()
                && let Some(corners) = preview.world(|world| seen(world, &motions))
            {
                preview.frame(corners);
            }
            untrack(|| self.pose());
        }
    }

    /// Where the control is, how it is turned, and how the model below it is. None for shapes.
    pub fn place(self, control: &Control) -> Option<Spot> {
        let joint = self.motions.with(|m| joint(m.as_ref()?, control))?;
        self.spots.with(|s| s.get(joint).copied())
    }

    /// How far a control is turned and moved. A hand or foot that is not held yet begins where it
    /// is now.
    pub fn now(self, control: &Control) -> (Quat, Vec3) {
        let (doc, time) = (self.open.get(), self.sheet.time.get());
        let is_new = control.moves(&doc.0).is_none_or(|m| m.is_empty());
        if !matches!(control, Control::Handle(_)) || !is_new {
            return edit::now(&doc.0, control, time);
        }
        let start = || {
            let motions = self.motions.get()?;
            let is = self.place(control)?;
            let mut below = Vec::new();
            doc.0.rig(&motions).ok()?.below(time, &mut below);
            motions.stand(&mut below);
            let below = below[joint(&motions, control)?];
            let turn = is.rotation * below.rotation.inverse();
            Some((turn.normalize(), is.translation - below.translation))
        };
        start().unwrap_or((Quat::IDENTITY, Vec3::ZERO))
    }

    /// Turns and moves a control at this time. None leaves what there is.
    pub fn put(self, control: &Control, turn: Option<Quat>, place: Option<Vec3>) {
        let time = self.sheet.time.get_untracked();
        let (now, is_new) = untrack(|| {
            let is_new = self
                .open
                .with(|d| control.moves(&d.0).is_none_or(|m| m.is_empty()));
            (self.now(control), is_new)
        });
        // Whoever is held for the first time would jump otherwise.
        let all = is_new && matches!(control, Control::Handle(_));
        self.edit(&format!("put {}", control.id()), |clip| {
            if let Some(turn) = turn.or(all.then_some(now.0)) {
                edit::set_turn(clip, control, time, turn);
            }
            if let Some(place) = place.or(all.then_some(now.1)) {
                edit::set_place(clip, control, time, place);
            }
        });
    }

    /// Writes down how the control is at this time.
    pub fn add_key(self, control: &Control, time: f32) {
        let is_new = untrack(|| {
            self.open
                .with(|d| control.moves(&d.0).is_none_or(|m| m.is_empty()))
        });
        if is_new && matches!(control, Control::Handle(_)) {
            self.put(control, None, None);
            return;
        }
        self.edit("", |clip| edit::add_key(clip, control, time));
    }

    /// Holds both feet where they are now, so that the body can go down between them.
    pub fn hold_feet(self) {
        self.open.hold(true);
        for foot in ["left foot", "right foot"] {
            let foot = Control::Handle(foot.into());
            if untrack(|| self.place(&foot)).is_some() {
                self.add_key(&foot, self.sheet.time.get_untracked());
            }
        }
        self.open.hold(false);
    }

    /// The models of the project that can move, that of the selected object first.
    pub fn models(self) -> Vec<String> {
        let folder = self.desk.folder();
        let mut files = untrack(|| self.desk.files(crate::open::MODELS));
        files.retain(|f| tried::can_move(&folder.join(f)));
        let model = |id: ObjectId| match self.desk.setting(id, "shape", "model") {
            Some(Value::Text(model)) => Some(model),
            _ => None,
        };
        let own = untrack(|| self.desk.selected().and_then(model));
        files.sort_by_key(|f| Some(f) != own.as_ref());
        files
    }

    /// Makes a new clip.
    pub fn create(self) {
        let clip = Clip {
            model: self.models().into_iter().next().unwrap_or_default(),
            seconds: 2.0,
            ..Clip::default()
        };
        self.open
            .create("movements", "movement", ae_gem_animation::CLIP, &Doc(clip));
    }

    /// Lets time go on by some seconds while it plays.
    pub fn advance(self, seconds: f32) {
        let time = self.sheet.time.get_untracked() + seconds;
        let whole = untrack(|| self.seconds());
        self.sheet.time.set(time.rem_euclid(whole));
    }

    /// The lines of the timeline: what has keys, and what is chosen.
    pub fn lines(self) -> Vec<Line> {
        let own = self.control();
        self.open.with(|doc| {
            let mut all = edit::controls(&doc.0);
            all.extend(own.filter(|own| !all.contains(own)));
            all.iter().map(|c| line(&doc.0, c)).collect()
        })
    }

    /// The keys that are chosen.
    pub fn chosen(self) -> BTreeSet<Mark> {
        let own = |(id, at): &timeline::Mark| Some((Control::from_id(id)?, *at));
        self.sheet
            .chosen
            .with(|all| all.iter().filter_map(own).collect())
    }

    fn set_chosen(self, marks: BTreeSet<Mark>) {
        let marks = marks.into_iter().map(|(c, at)| (c.id(), at));
        self.sheet.chosen.set(marks.collect());
    }

    pub fn act(self, act: Act) {
        match act {
            Act::Seek(time) => {
                self.plays.set_if_changed(false);
                self.sheet.time.set_if_changed(time);
            }
            Act::Grab => {
                let grabbed = (self.open.get(), self.chosen());
                self.grabbed.set(Some(grabbed));
                self.open.hold(true);
            }
            Act::Shift(by) => {
                let Some((from, chosen)) = self.grabbed.get_untracked() else {
                    return;
                };
                let mut clip = from.0.clone();
                let chosen = edit::shift(&mut clip, &chosen, by);
                self.edit("", |own| *own = clip);
                self.set_chosen(chosen);
            }
            Act::Drop => {
                self.grabbed.set(None);
                self.open.hold(false);
            }
            Act::Remove => {
                let chosen = self.chosen();
                self.set_chosen(BTreeSet::new());
                self.edit("", |clip| edit::remove(clip, &chosen));
            }
            Act::Copy => {
                let chosen = self.chosen();
                if !chosen.is_empty() {
                    self.copied.set(Some((self.open.get(), chosen)));
                }
            }
            Act::Paste => {
                let Some((from, marks)) = self.copied.get_untracked() else {
                    return;
                };
                let time = self.sheet.time.get_untracked();
                let mut new = BTreeSet::new();
                self.edit("", |clip| new = edit::paste(clip, &from.0, &marks, time));
                self.set_chosen(new);
            }
            Act::Add(id, time) => {
                if let Some(control) = Control::from_id(&id) {
                    self.sheet.time.set_if_changed(time);
                    self.add_key(&control, time);
                }
            }
            Act::Play => self.plays.update(|p| *p = !*p),
            Act::Stretch(..) => {}
        }
    }
}

fn line(clip: &Clip, control: &Control) -> Line {
    let (icon, ink) = control.look();
    let items = edit::times(clip, control)
        .into_iter()
        .map(|(at, how)| Item {
            id: edit::mark(at),
            at,
            long: 0.0,
            name: String::new(),
            ink,
            form: match how {
                How::Soft => Form::Ball,
                How::Even => Form::Diamond,
                How::Hold => Form::Square,
            },
        });
    Line {
        id: control.id(),
        name: control.title(),
        icon: Some((icon, ink)),
        items: items.collect(),
    }
}

/// The joint that a control moves.
pub fn joint(motions: &Motions, control: &Control) -> Option<usize> {
    match control {
        Control::Handle(name) => handle(motions, name).map(|limb| limb.end),
        Control::Joint(name) => motions.joint(name),
        Control::Shape(_) => None,
    }
}

/// The box around a model. A head alone has no joints that say how large it is, so its triangles
/// are asked.
fn seen(world: &World, motions: &Motions) -> [Vec3; 2] {
    let around = |all: &mut dyn Iterator<Item = Vec3>| {
        let empty = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        all.fold(empty, |[low, high], p| [low.min(p), high.max(p)])
    };
    let mut spots: Vec<Spot> = motions.joints.iter().map(|j| j.rest).collect();
    motions.stand(&mut spots);
    let mut corners = around(&mut spots.iter().map(|s| s.translation));
    if (corners[1] - corners[0]).max_element() < 0.1 {
        let meshes = world.get_resource::<Meshes>();
        let mesh = tried::character(world).and_then(|c| meshes?.shape(c));
        if let Some(mesh) = mesh {
            corners = around(&mut mesh.vertices.iter().map(|v| v.position.into()));
        }
    }
    let [low, high] = corners;
    if !low.is_finite() || !high.is_finite() {
        return [Vec3::splat(-0.5), Vec3::splat(0.5)];
    }
    let more = (high - low).max_element() * 0.04;
    [low - more, high + more]
}

/// Shows a pose and a face. False if the character is not there yet.
fn hold(world: &mut World, motions: &Arc<Motions>, pose: &[Spot], shapes: &[f32]) -> bool {
    let Some(entity) = tried::character(world) else {
        return false;
    };
    let Some(animator) = world.get::<Animator>(entity) else {
        return false;
    };
    // The world may still have the model before.
    if animator.motions().joints.len() != motions.joints.len() {
        return false;
    }
    let own = Arc::clone(animator.motions());
    if world.get::<Figure>(entity).is_none() {
        world.entity_mut(entity).insert(Figure::over(own));
    }
    if let Some(mut figure) = world.get_mut::<Figure>(entity) {
        figure.hold(pose);
    }
    if let Some(mut face) = world.get_mut::<Face>(entity) {
        face.hold(Some(shapes));
    }
    true
}

impl Control {
    /// A name that no other control has.
    pub fn id(&self) -> String {
        let kind = match self {
            Self::Handle(_) => 'h',
            Self::Joint(_) => 'j',
            Self::Shape(_) => 's',
        };
        format!("{kind}{}", self.name())
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let mut letters = id.chars();
        let kind = letters.next()?;
        let name = letters.as_str().to_owned();
        match kind {
            'h' => Some(Self::Handle(name)),
            'j' => Some(Self::Joint(name)),
            's' => Some(Self::Shape(name)),
            _ => None,
        }
    }

    /// Its picture and colour.
    pub fn look(&self) -> (kit::Icon, ae_editor::astra::Color) {
        match self {
            Self::Handle(_) => (kit::icons::MARK, kit::CARE),
            Self::Joint(_) => (kit::icons::CHAIN, kit::EDGE),
            Self::Shape(_) => (kit::icons::SLIDERS, kit::GO),
        }
    }
}
