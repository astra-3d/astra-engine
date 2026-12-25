//! The tools, and what can be set for each.

use ae_editor::astra::reactive::Signal;
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::Toggle;
use ae_editor::kit::{self, Icon, icons};
use ae_gem_terrain::{LAYERS, Tool};

use crate::{COLORS, Values, number};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Raise,
    Smooth,
    Flatten,
    Ramp,
    Steps,
    Noise,
    Slide,
    Rain,
    Erase,
    Dig,
    Fill,
    Paint,
    Way,
    Stamp,
    Cut,
}

/// All of them, as they stand in the panel.
pub(crate) const TOOLS: [Kind; 15] = [
    Kind::Raise,
    Kind::Smooth,
    Kind::Flatten,
    Kind::Ramp,
    Kind::Steps,
    Kind::Noise,
    Kind::Slide,
    Kind::Rain,
    Kind::Erase,
    Kind::Dig,
    Kind::Fill,
    Kind::Paint,
    Kind::Way,
    Kind::Stamp,
    Kind::Cut,
];

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Raise => "Raise  ·  ⇧ lowers",
            Self::Smooth => "Smooth",
            Self::Flatten => "Flatten",
            Self::Ramp => "Ramp",
            Self::Steps => "Terraces",
            Self::Noise => "Noise",
            Self::Slide => "Loose ground slides",
            Self::Rain => "Rain washes out",
            Self::Erase => "Back to level ground",
            Self::Dig => "Make a hole",
            Self::Fill => "Close holes",
            Self::Paint => "Paint a layer",
            Self::Way => "Road or river",
            Self::Stamp => "Stamp  ·  ⇧ presses in",
            Self::Cut => "Take a square away",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Raise => icons::MOUNTAINS,
            Self::Smooth => icons::WAVES,
            Self::Flatten => icons::LEVEL_GROUND,
            Self::Ramp => icons::RAMP,
            Self::Steps => icons::STAIRS,
            Self::Noise => icons::NOISE,
            Self::Slide => icons::SLIDE,
            Self::Rain => icons::RAIN,
            Self::Erase => icons::ERASER,
            Self::Dig => icons::SHOVEL,
            Self::Fill => icons::HOLE,
            Self::Paint => icons::BRUSH,
            Self::Way => icons::ROAD,
            Self::Stamp => icons::STAMP,
            Self::Cut => icons::TRASH,
        }
    }

    /// Whether it goes on while the pointer rests.
    pub fn sprays(self) -> bool {
        !matches!(
            self,
            Self::Ramp | Self::Dig | Self::Fill | Self::Way | Self::Stamp | Self::Cut
        )
    }

    /// What one touch does. `height` is that of the ground where the stroke began.
    pub fn tool(self, values: Values, is_opposite: bool, height: f32, seed: u32) -> Option<Tool> {
        let radius = values.radius.get_untracked() as f32;
        Some(match self {
            Self::Raise => {
                let by = radius * 0.03;
                Tool::Raise(if is_opposite { -by } else { by })
            }
            Self::Smooth => Tool::Smooth,
            Self::Flatten => Tool::Flatten {
                to: height,
                which: values.flattens(),
            },
            Self::Ramp | Self::Way | Self::Stamp | Self::Cut => return None,
            Self::Steps => Tool::Steps(values.step.get_untracked() as f32),
            Self::Noise => {
                let up = values.height.get_untracked() as f32 * 0.1;
                Tool::Noise {
                    size: values.hills.get_untracked() as f32,
                    height: if is_opposite { -up } else { up },
                    seed,
                }
            }
            Self::Slide => Tool::Slide((values.steep.get_untracked() as f32).to_radians().tan()),
            Self::Rain => Tool::Rain {
                drops: values.drops.get_untracked() as f32,
                seed,
            },
            Self::Erase => Tool::Erase,
            Self::Dig if is_opposite => Tool::Fill,
            Self::Dig => Tool::Dig,
            Self::Fill => Tool::Fill,
            Self::Paint => Tool::Paint(values.layer.get_untracked()),
        })
    }

    /// The rows for what only this tool has.
    pub fn rows(self, values: Values) -> Vec<Element> {
        let one = |name, field| vec![kit::row(name, vec![(1.0, field)])];
        match self {
            Self::Flatten => {
                let names = ["Everything", "Only what is lower", "Only what is higher"];
                one("Changes", kit::choice("Changes", &names, values.flattens))
            }
            Self::Steps => one("Height", number("Height", values.step, 0.5, 200.0, " m")),
            Self::Noise => {
                let mut rows = one("Hills", number("Hills", values.hills, 4.0, 5000.0, " m"));
                rows.extend(one(
                    "Height",
                    number("Height", values.height, 0.1, 1000.0, " m"),
                ));
                rows
            }
            Self::Slide => one("Steepest", number("Steepest", values.steep, 1.0, 80.0, "°")),
            Self::Rain => one("Drops", number("Drops", values.drops, 1.0, 20.0, "")),
            Self::Way => {
                let layers: Vec<&str> = std::iter::once("None").chain(LAYERS).collect();
                let mut rows = one(
                    "Steepest",
                    number("Steepest", values.climb, 0.0, 100.0, " %"),
                );
                rows.extend(one(
                    "Depth",
                    number("Depth", values.depth, 0.0, 200.0, " m"),
                ));
                rows.extend(one("Paint", kit::choice("Paint", &layers, values.paints)));
                rows
            }
            Self::Stamp => {
                let mut rows = one(
                    "Height",
                    number("Height", values.press, -5000.0, 5000.0, " m"),
                );
                rows.extend(one("Turn", number("Turn", values.turn, -180.0, 180.0, "°")));
                rows.push(switch("Mirror", values.is_mirrored));
                rows
            }
            Self::Paint => {
                let says = move || (LAYERS[values.layer.get()].to_owned(), kit::LABEL);
                let mut rows = vec![kit::head(says, [])];
                let all = LAYERS.iter().enumerate().map(|(i, name)| {
                    let choose =
                        move |_: &mut ae_editor::astra::ui::EventCx<'_>| values.layer.set(i);
                    let draw = move |cx: &mut ae_editor::astra::ui::PaintCx<'_>, r, _| {
                        swatch(cx, r, kit::hex(COLORS[i]), values.layer.get() == i);
                    };
                    (-26.0, kit::drawn(name, [26.0; 2], choose, draw))
                });
                rows.push(kit::row("", all.collect()));
                rows
            }
            _ => vec![],
        }
    }
}

/// A switch with its name.
pub(crate) fn switch(name: &'static str, value: Signal<bool>) -> Element {
    let toggle: Element = Toggle::new(value).named(name).into();
    kit::row(name, vec![(-44.0, toggle)])
}

fn swatch(
    cx: &mut ae_editor::astra::ui::PaintCx<'_>,
    r: ae_editor::astra::Rect,
    color: ae_editor::astra::Color,
    is_on: bool,
) {
    let far = if is_on { 10.0 } else { 7.0 };
    let middle = r.center();
    let square =
        ae_editor::astra::Rect::from_xywh(middle.x - far, middle.y - far, far * 2.0, far * 2.0);
    cx.list().fill_rounded_rect(square, 3.0, color);
}
