//! The list of the kinds of plants, and the values of one.

use std::rc::Rc;

use ae_editor::Desk;
use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, batch, effect, signal, untrack};
use ae_editor::astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget,
};
use ae_editor::astra::widgets::{Flex, TextCache, Toggle};
use ae_editor::astra::{Color, PointerButton, Rect};
use ae_editor::kit::{self, icons};
use ae_gem_terrain::LAYERS;
use ae_gem_vegetation::{Garden, PlantKind};

use crate::planter::Planter;
use crate::{Values, choose_model, garden_of, number, slider};

/// A kind in the list.
struct Line {
    name: String,
    id: u8,
    values: Values,
    text: TextCache,
}

/// The row of a kind: a click shows its values and takes it alone, and the brush beside its name
/// takes it along with others.
pub(crate) fn line(desk: Desk, values: Values, planter: &Rc<Planter>, kind: &PlantKind) -> Element {
    let id = kind.id;
    let is_held = move || {
        let is_held = values.held.with(|held| held.contains(&id));
        (icons::BRUSH, is_held)
    };
    let hold = kit::changing(is_held, "Hold this one too", move |_| {
        values.held.update(|held| {
            if held.contains(&id) {
                held.retain(|own| *own != id);
            } else {
                held.push(id);
            }
        });
    });
    let planter = Rc::clone(planter);
    let remove = kit::button(icons::TRASH, "Remove this kind", move |_| {
        let Some(garden) = garden_of(desk) else {
            return;
        };
        let mut kinds = garden.kinds().to_vec();
        kinds.retain(|kind| kind.id != id);
        garden.set_kinds(kinds);
        planter.save(&garden);
        values.list.update(|n| *n += 1);
    });
    Element::new(Line {
        name: kind.name.clone(),
        id,
        values,
        text: TextCache::default(),
    })
    .children([hold, remove])
}

impl Widget for Line {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(kit::HIGH))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        const WIDE: f32 = 26.0;
        let r = cx.rect();
        let top = r.center().y - WIDE / 2.0;
        cx.place_child(0, Rect::from_xywh(r.x() + 10.0, top, WIDE, WIDE));
        let right = r.max.x - 10.0 - WIDE;
        cx.place_child(1, Rect::from_xywh(right, top, WIDE, WIDE));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let is_shown = self.values.shown.get() == Some(self.id);
        kit::ground(cx, r, is_shown, false);
        let color = if is_shown { kit::TITLE } else { kit::LABEL };
        let room = [r.x() + 42.0, r.max.x - 42.0];
        kit::line(cx, &mut self.text, &self.name, room, r.center().y, color);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let Event::PointerDown {
            button: PointerButton::Primary,
            ..
        } = event
        else {
            return Propagation::Continue;
        };
        batch(|| {
            self.values.held.set(vec![self.id]);
            self.values.shown.set(Some(self.id));
        });
        cx.request_paint();
        Propagation::Stop
    }
    fn label(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

/// A number of a kind, as a field shows it.
type Number = (Signal<f64>, fn(&mut PlantKind) -> &mut f32, f64);

/// Makes signals for the values of a kind, and writes them back when they change.
struct Numbers {
    kind: PlantKind,
    all: Vec<Number>,
}

impl Numbers {
    /// `times` is for those that are shown in percent.
    fn get(&mut self, own: fn(&mut PlantKind) -> &mut f32, times: f64) -> Signal<f64> {
        let value = signal(f64::from(*own(&mut self.kind)) * times);
        self.all.push((value, own, times));
        value
    }
}

/// The rows with the values of a kind.
pub(crate) fn settings(
    desk: Desk,
    values: Values,
    planter: &Rc<Planter>,
    garden: &Garden,
    kind: &PlantKind,
) -> Vec<Element> {
    let id = kind.id;
    let mut all = Numbers {
        kind: kind.clone(),
        all: vec![],
    };
    let density = all.get(|k| &mut k.density, 1.0);
    let gap = all.get(|k| &mut k.gap, 1.0);
    let [small, large] = [
        all.get(|k| &mut k.size[0], 1.0),
        all.get(|k| &mut k.size[1], 1.0),
    ];
    let lean = all.get(|k| &mut k.lean, 1.0);
    let align = all.get(|k| &mut k.align, 100.0);
    let sink = all.get(|k| &mut k.sink, 1.0);
    let [flat, steep] = [
        all.get(|k| &mut k.slope[0], 1.0),
        all.get(|k| &mut k.slope[1], 1.0),
    ];
    let [low, high] = [
        all.get(|k| &mut k.height[0], 1.0),
        all.get(|k| &mut k.height[1], 1.0),
    ];
    let clumps = all.get(|k| &mut k.clumps, 100.0);
    let clump_size = all.get(|k| &mut k.clump_size, 1.0);
    let reach = all.get(|k| &mut k.reach, 1.0);
    let [solid, tall] = [
        all.get(|k| &mut k.solid, 1.0),
        all.get(|k| &mut k.tall, 1.0),
    ];
    let (turns, grows) = (signal(kind.turns), signal(kind.grows));
    let layers = signal(kind.layers.clone());
    let numbers = all.all;
    let (own, keeper) = (garden.clone(), Rc::clone(planter));
    effect(move || {
        let new: Vec<f32> = (numbers.iter())
            .map(|(value, _, times)| (value.get() / times) as f32)
            .collect();
        let (turns, grows, layers) = (turns.get(), grows.get(), layers.get());
        let mut kinds = own.kinds().to_vec();
        let Some(kind) = kinds.iter_mut().find(|kind| kind.id == id) else {
            return;
        };
        for ((_, of, _), new) in numbers.iter().zip(new) {
            *of(kind) = new;
        }
        (kind.turns, kind.grows, kind.layers) = (turns, grows, layers);
        let before = own.version().1;
        own.set_kinds(kinds);
        if own.version().1 != before {
            untrack(|| keeper.save(&own));
        }
    });

    let models = Rc::new(kind.models.clone());
    let change = {
        let (own, keeper) = (garden.clone(), Rc::clone(planter));
        move |models: Vec<String>| {
            let mut kinds = own.kinds().to_vec();
            if let Some(kind) = kinds.iter_mut().find(|kind| kind.id == id) {
                kind.models = models;
            }
            own.set_kinds(kinds);
            keeper.save(&own);
            values.list.update(|n| *n += 1);
        }
    };
    let add = {
        let (models, change) = (Rc::clone(&models), change.clone());
        kit::button(icons::PLUS, "Add another model", move |cx| {
            let (models, change) = (Rc::clone(&models), change.clone());
            choose_model(desk, cx, move |model| {
                let mut models = models.to_vec();
                models.push(model.to_owned());
                change(models);
            });
        })
    };
    let one = |name: &str, field| kit::row(name, vec![(1.0, field)]);
    let two = |name: &str, a, b| kit::row(name, vec![(1.0, a), (1.0, b)]);
    let mut rows = vec![kit::title("Models", [add])];
    for (i, name) in models.iter().enumerate() {
        let (all, change) = (Rc::clone(&models), change.clone());
        let mut buttons = vec![];
        if models.len() > 1 {
            buttons.push(kit::button(icons::CROSS, "Remove this model", move |_| {
                let mut models = all.to_vec();
                models.remove(i);
                change(models);
            }));
        }
        let name = name.rsplit('/').next().unwrap_or(name).to_owned();
        rows.push(kit::head(move || (name.clone(), kit::LABEL), buttons));
    }
    const MOST: [f64; 2] = [0.0, PlantKind::DENSEST as f64];
    const HEIGHTS: [f64; 2] = [-12_000.0, 12_000.0];
    rows.extend([
        kit::title("How they stand", []),
        one("On 100 m²", number("On 100 m²", density, MOST, "", 1)),
        one("Apart", number("Apart", gap, [0.0, 100.0], " m", 2)),
        two(
            "Size",
            number("Smallest", small, [0.01, 100.0], "", 2),
            number("Largest", large, [0.01, 100.0], "", 2),
        ),
        toggle("Turned", turns),
        one("Leaning", number("Leaning", lean, [0.0, 90.0], "°", 0)),
        slider("Straight on slopes", align),
        one("Deeper", number("Deeper", sink, [-10.0, 10.0], " m", 2)),
        one(
            "Seen up to",
            number("Seen up to", reach, [10.0, 8000.0], " m", 0),
        ),
        kit::title("Where they grow", []),
        toggle("Automatic", grows),
        two(
            "Slope",
            number("Least slope", flat, [0.0, 90.0], "°", 0),
            number("Most slope", steep, [0.0, 90.0], "°", 0),
        ),
        one("Lowest", number("Lowest", low, HEIGHTS, " m", 0)),
        one("Highest", number("Highest", high, HEIGHTS, " m", 0)),
        slider("Free between groups", clumps),
        one(
            "Groups",
            number("Size of groups", clump_size, [1.0, 1000.0], " m", 0),
        ),
        kit::row("Ground", ground(layers)),
        kit::title("Solid", []),
        two(
            "Trunk",
            number("Radius of the trunk", solid, [0.0, 50.0], " m", 2),
            number("Height of the trunk", tall, [0.1, 200.0], " m", 1),
        ),
    ]);
    vec![Flex::column().with(rows)]
}

/// A switch with its name.
pub(crate) fn toggle(name: &'static str, value: Signal<bool>) -> Element {
    let toggle: Element = Toggle::new(value).named(name).into();
    kit::row(name, vec![(-44.0, toggle)])
}

/// The layers of land, of which some can be chosen.
fn ground(layers: Signal<Vec<u8>>) -> Vec<(f32, Element)> {
    /// The colours of the layers in the mode Terrain.
    const COLORS: [u32; LAYERS.len()] = [
        0x006F_A84B,
        0x008D_8A85,
        0x00D9_BE82,
        0x00EE_F3F7,
        0x003E_6B35,
        0x00A8_7B62,
        0x005A_5D63,
        0x003F_8CF0,
    ];
    let all = (0_u8..).zip(LAYERS).zip(COLORS);
    let all = all.map(|((i, name), color)| {
        let choose = move |_: &mut EventCx<'_>| {
            layers.update(|all| {
                if all.contains(&i) {
                    all.retain(|own| *own != i);
                } else {
                    all.push(i);
                }
            });
        };
        let draw = move |cx: &mut PaintCx<'_>, r: Rect, _: Color| {
            let is_on = layers.with(|all| all.contains(&i));
            let far = if is_on { 8.0 } else { 5.0 };
            let middle = r.center();
            let square = Rect::from_xywh(middle.x - far, middle.y - far, far * 2.0, far * 2.0);
            let color = kit::hex(color);
            cx.list().fill_rounded_rect(square, 3.0, color);
        };
        (1.0, kit::drawn(name, [20.0; 2], choose, draw))
    });
    all.collect()
}
