//! The tools, and what can be set for each.

use ae_editor::astra::reactive::{Signal, signal};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::Toggle;
use ae_editor::kit::{self, Icon, icons};
use ae_gem_terrain::{LAYERS, Tool, Way};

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
    Road,
    River,
    Stamp,
    Cut,
}

/// All of them, as they stand in the panel.
pub(crate) const TOOLS: [Kind; 16] = [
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
    Kind::Road,
    Kind::River,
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
            Self::Road => "Road",
            Self::River => "River bed",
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
            Self::Road => icons::ROAD,
            Self::River => icons::WATER,
            Self::Stamp => icons::STAMP,
            Self::Cut => icons::TRASH,
        }
    }

    /// Whether it goes on while the pointer rests.
    pub fn sprays(self) -> bool {
        !matches!(
            self,
            Self::Ramp
                | Self::Dig
                | Self::Fill
                | Self::Road
                | Self::River
                | Self::Stamp
                | Self::Cut
        )
    }

    /// The values of a road or a river, for the tools that lay one.
    pub fn course(self, values: Values) -> Option<Course> {
        match self {
            Self::Road => Some(values.courses[0]),
            Self::River => Some(values.courses[1]),
            _ => None,
        }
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
            Self::Ramp | Self::Road | Self::River | Self::Stamp | Self::Cut => return None,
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
            Self::Ramp => {
                let says = "Press at one end, and let go at the other";
                vec![kit::head(move || (says.to_owned(), kit::LABEL), [])]
            }
            Self::Road => values.courses[0].rows(false),
            Self::River => values.courses[1].rows(true),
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

/// What a road or a river is like.
#[derive(Clone, Copy)]
pub(crate) struct Course {
    wide: Signal<f64>,
    side: Signal<f64>,
    /// How steep, in percent.
    climb: Signal<f64>,
    depth: Signal<f64>,
    /// The layer, after "None".
    paints: Signal<usize>,
}

impl Course {
    /// One with a width, a depth, and a layer that is painted.
    pub fn new(wide: f64, climb: f64, depth: f64, layer: &str) -> Self {
        let layer = LAYERS.iter().position(|name| *name == layer);
        Self {
            wide: signal(wide),
            side: signal(8.0),
            climb: signal(climb),
            depth: signal(depth),
            paints: signal(layer.map_or(0, |i| i + 1)),
        }
    }

    /// From its middle to where the ground stays as it is, and to its own edge. It is followed.
    pub fn reach(self) -> [f32; 2] {
        let half = self.wide.get() as f32 / 2.0;
        [half + self.side.get() as f32, half]
    }

    /// Makes it narrower or wider.
    pub fn resize(self, times: f32) {
        let wide = self.wide.get_untracked() * f64::from(times);
        self.wide.set(wide.clamp(1.0, 500.0));
    }

    pub fn way(self) -> Way {
        Way {
            width: self.wide.get_untracked() as f32,
            side: self.side.get_untracked() as f32,
            steepest: self.climb.get_untracked() as f32 / 100.0,
            depth: self.depth.get_untracked() as f32,
            layer: self.paints.get_untracked().checked_sub(1),
        }
    }

    fn rows(self, is_river: bool) -> Vec<Element> {
        let layers: Vec<&str> = std::iter::once("None").chain(LAYERS).collect();
        let says = "Hold the button and draw, then let go";
        let one = |name, field| kit::row(name, vec![(1.0, field)]);
        let metres = |name, value, low| number(name, value, low, 500.0, " m");
        let mut rows = vec![
            kit::head(move || (says.to_owned(), kit::LABEL), []),
            one("Width  ·  [ ]", metres("Width", self.wide, 1.0)),
            one("Slopes", metres("Slopes", self.side, 0.0)),
            one("Steepest", number("Steepest", self.climb, 0.0, 100.0, " %")),
        ];
        if is_river {
            rows.push(one("Depth", metres("Depth", self.depth, 0.0)));
        }
        rows.push(one("Paint", kit::choice("Paint", &layers, self.paints)));
        rows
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
