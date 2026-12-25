//! Where in the graph one is: the layer, and the states into which one has gone. A click on a name
//! goes back there.

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::untrack;
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::widgets::TextCache;
use ae_editor::astra::{CursorIcon, Point, PointerButton, Rect};
use ae_editor::kit::{self, IconText, icons};

use crate::open::Open;
use crate::side::layer_name;

/// How high it is.
pub const HIGH: f32 = 28.0;
/// Between two names.
const GAP: f32 = 22.0;

/// The names above the states.
pub fn way(open: Open) -> Element {
    Element::new(Way {
        open,
        near: None,
        texts: Vec::new(),
        icons: Vec::new(),
    })
}

struct Way {
    open: Open,
    near: Option<usize>,
    texts: Vec<TextCache>,
    icons: Vec<IconText>,
}

impl Way {
    fn names(&self) -> Vec<String> {
        let place = self.open.place.get();
        self.open.graph.with(|g| {
            let layer = g.layers.get(place.layer).map(|l| l.joint.as_str());
            let layer = layer_name(place.layer, layer.unwrap_or_default());
            [layer].into_iter().chain(place.names(g)).collect()
        })
    }

    fn rects(names: &[String], r: Rect) -> Vec<Rect> {
        let mut x = r.x() + 6.0;
        let place = |name: &String| {
            let own = Rect::from_xywh(x, r.y(), kit::width(name), r.height());
            x = own.max.x + GAP;
            own
        };
        names.iter().map(place).collect()
    }

    fn at(&self, r: Rect, at: Point) -> Option<usize> {
        let names = untrack(|| self.names());
        Self::rects(&names, r).iter().position(|r| r.contains(at))
    }
}

impl Widget for Way {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(HIGH))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let (names, r) = (self.names(), cx.rect());
        self.texts.resize_with(names.len(), Default::default);
        self.icons.resize_with(names.len(), Default::default);
        let middle = r.center().y;
        for (i, (name, at)) in names.iter().zip(Self::rects(&names, r)).enumerate() {
            let ink = if i + 1 == names.len() || self.near == Some(i) {
                kit::TITLE
            } else {
                kit::LABEL
            };
            kit::line(cx, &mut self.texts[i], name, [at.x(), r.max.x], middle, ink);
            if i + 1 < names.len() {
                let next = Point::new(at.max.x + GAP * 0.5, middle);
                self.icons[i].paint(cx, icons::RIGHT, next, 11.0, kit::LABEL);
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerMove { position } => {
                let near = self.at(cx.rect(), *position);
                if near.is_some() {
                    cx.set_cursor(CursorIcon::Pointer);
                }
                if near != self.near {
                    self.near = near;
                    cx.request_paint();
                }
                Propagation::Continue
            }
            Event::PointerLeave => {
                self.near = None;
                cx.request_paint();
                Propagation::Continue
            }
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                let Some(depth) = self.at(cx.rect(), *position) else {
                    return Propagation::Continue;
                };
                self.open.go_to(self.open.place.get_untracked().cut(depth));
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn role(&self) -> Role {
        Role::List
    }

    fn label(&self) -> Option<String> {
        Some("Where this is".into())
    }

    fn access_items(&self, r: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        let names = untrack(|| self.names());
        let rects = Self::rects(&names, r);
        let all = names.into_iter().zip(rects);
        all.map(|(name, rect)| AccessItem {
            role: Role::ListItem,
            label: format!("Back to {name}"),
            rect,
            state: AccessState::default(),
            ..Default::default()
        })
        .collect()
    }
}
