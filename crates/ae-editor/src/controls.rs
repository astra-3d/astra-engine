//! What the player can do, and with which keys, buttons and sticks.

use crate::document::Document;
use crate::look::{self, Pictured};
use crate::parts::button;
use astra::layout::{Align, Extent, SizeHint};
use astra::reactive::untrack;
use astra::ui::{ArrangeCx, Element, EventCx, MeasureCx, PaintCx, Role, Widget};
use astra::widgets::{
    Button, Dialog, Dropdown, Dynamic, Flex, Label, MenuEntry, ScrollArea, TextCache,
};
use astra::{Insets, Rect};
use astra_engine_client::script::{Control, Controls, Press};

/// Height of a row.
const ROW: f32 = 34.;
const SIDE: f32 = 14.;

pub fn controls(document: Document) -> Element {
    let list = Dynamic::new(
        move || document.controls.get(),
        move |controls| {
            let rows: Vec<Element> = match controls {
                Ok(all) => {
                    let rows = all.iter().map(|control| row(document, control));
                    rows.chain([below(document)]).collect()
                }
                Err(error) => vec![
                    Flex::row()
                        .padding(Insets::symmetric(SIDE, 8.))
                        .with([Label::new(error.clone()).into()]),
                ],
            };
            Flex::column()
                .padding(Insets::symmetric(0., 8.))
                .cross_align(Align::Fill)
                .with(rows)
        },
    );
    ScrollArea::new().auto_hide().with(list)
}

fn below(document: Document) -> Element {
    let add = Button::with_context("Add a control", move |cx| {
        Dialog::prompt(cx, "New control", "Crouch".into(), move |name| {
            let name = name.trim().to_owned();
            if is_free(document, &name) {
                document.change_controls(|all| all.push(Control { name, by: vec![] }));
            }
        });
    });
    let usual = Button::with_context("The usual ones", move |_| {
        document.change_controls(|all| {
            for control in Controls::usual() {
                match all.iter_mut().find(|c| c.name == control.name) {
                    Some(old) => *old = control,
                    None => all.push(control),
                }
            }
        });
    });
    Flex::row()
        .spacing(8.)
        .main_align(Align::Center)
        .padding(Insets::symmetric(SIDE, 12.))
        .with([add.flat().into(), usual.flat().into()])
}
/// Whether a control can have this name. If not, it says why.
fn is_free(document: Document, name: &str) -> bool {
    let all = document.controls.get_untracked().unwrap_or_default();
    if name.is_empty() {
        document.tell("A control needs a name.");
    } else if all.iter().any(|c| c.name == name) {
        document.tell(format!("There is a control {name} already."));
    } else {
        return true;
    }
    false
}
/// Changes one control, whatever its place is by now.
fn change(document: Document, name: &str, change: impl FnOnce(&mut Control)) {
    document.change_controls(|all| {
        if let Some(control) = all.iter_mut().find(|c| c.name == name) {
            change(control);
        }
    });
}
/// Everything that can be pressed, to choose from.
fn choose(cx: &mut EventCx<'_>, document: Document, name: &str, instead: Option<Press>) {
    let all = document.controls.get_untracked().unwrap_or_default();
    let entries = Press::all().map(|press| {
        let users = all.iter().filter(|c| c.by.contains(&press));
        let users: Vec<_> = users.map(|c| c.name.as_str()).collect();
        let name = name.to_owned();
        let set = move |_: &mut EventCx<'_>| {
            change(document, &name, |c| {
                let place = c.by.iter().position(|p| Some(*p) == instead);
                c.by.retain(|p| *p != press && Some(*p) != instead);
                c.by.insert(place.unwrap_or(c.by.len()).min(c.by.len()), press);
            });
        };
        MenuEntry::item(press.to_string(), None, set)
            .selected(Some(press) == instead)
            .detail(users.join(", "))
    });
    Dropdown::new(entries.collect())
        .width(300.)
        .searchable("Search keys, buttons and sticks", "There is no such thing.")
        .open(cx);
}

fn row(document: Document, control: &Control) -> Element {
    let name = &control.name;
    let chips = control.by.iter().map(|&press| {
        let name = name.clone();
        let menu = move |cx: &mut EventCx<'_>| {
            let (first, second) = (name.clone(), name.clone());
            let other = MenuEntry::item("Something else…", None, move |cx| {
                choose(cx, document, &first, Some(press));
            });
            let remove = MenuEntry::item("Remove", None, move |_| {
                change(document, &second, |c| c.by.retain(|p| *p != press));
            });
            let entries = vec![other.icon(look::KEYS), remove.icon(look::BIN)];
            Dropdown::new(entries).open(cx);
        };
        Button::with_context(press.to_string(), menu).flat().into()
    });
    let add = {
        let name = name.clone();
        button(look::PLUS, "Another way to do it", move |cx| {
            choose(cx, document, &name, None);
        })
    };
    let more = {
        let name = name.clone();
        button(look::MORE, "More", move |cx| {
            let (first, second) = (name.clone(), name.clone());
            let rename = MenuEntry::item("Rename…", None, move |cx| {
                let old = first.clone();
                Dialog::prompt(cx, "Rename", old.clone(), move |new| {
                    let new = new.trim().to_owned();
                    if new != old && is_free(document, &new) {
                        change(document, &old, |c| c.name = new);
                    }
                });
            });
            let remove = MenuEntry::item("Remove", None, move |_| {
                document.change_controls(|all| all.retain(|c| c.name != second));
            });
            let entries = vec![rename.icon(look::RENAME), remove.icon(look::BIN)];
            Dropdown::new(entries).open(cx);
        })
    };
    let line = Line {
        name: name.clone(),
        text: TextCache::default(),
    };
    Element::new(line).children(chips.chain([add, more]))
}
/// The name of a control, then what it is done with, and more at the right.
struct Line {
    name: String,
    text: TextCache,
}
impl Line {
    fn first(r: Rect) -> f32 {
        r.x() + (r.width() * 0.2).clamp(90., 170.)
    }
}
impl Widget for Line {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(ROW))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let (last, end) = (cx.child_count() - 1, r.max.x - SIDE - 26.);
        let sizes: Vec<_> = cx.child_hints().iter().map(|h| h.preferred()).collect();
        let mut x = Self::first(r);
        for (i, size) in sizes.iter().enumerate().take(last) {
            // The button to add one can always be reached.
            let most = if i + 1 == last { end } else { end - 30. };
            let wide = size.width.min((most - x).max(0.));
            let y = r.center().y - size.height / 2.;
            cx.place_child(i, Rect::from_xywh(x, y, wide, size.height));
            x += wide + if wide > 0. { 6. } else { 0. };
        }
        let more = Rect::from_xywh(end, r.center().y - 13., 26., 26.);
        cx.place_child(last, more);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let room = [r.x() + SIDE, Self::first(r) - 8.];
        let y = r.center().y;
        crate::rows::line(cx, &mut self.text, &self.name, room, y, look::TITLE);
    }
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

/// Those of the project, or why they cannot be used.
pub fn read(folder: &std::path::Path) -> Result<Vec<Control>, String> {
    Controls::read(folder).map_err(|e| format!("{} cannot be used: {e}", Controls::FILE))
}
/// Whether any script or menu has to be told.
pub fn is_same(document: Document, new: &Result<Vec<Control>, String>) -> bool {
    untrack(|| document.controls.with(|old| old == new))
}
