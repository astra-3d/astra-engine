//! From places to pixels.

use std::sync::{Arc, Mutex};

use astra_core::{Color, CornerRadii, Point, Rect, Vec2};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{TONE_PASS, wgpu};
use astra_render::{Border, BoxShadow, DisplayList, GpuContext, RenderTarget, Renderer};

use crate::field::{self, Writing};
use crate::layout::{Laid, Look, LookItem, Node, Shaped, switch_size};
use crate::touch::{Hit, Scroller, Touched, What};

/// The name of the pass that draws the interface over the finished picture.
pub const INTERFACE_PASS: &str = "interface";

/// What the pass draws.
#[derive(Resource, Default)]
pub(crate) struct Drawing {
    list: DisplayList,
    scale: f32,
    /// Those that scroll around the present one, and what is seen of them.
    around: Vec<(usize, Rect)>,
}

fn color([r, g, b, a]: [f32; 4]) -> Color {
    Color::rgba(r, g, b, a)
}

pub(crate) fn rect(node: &Node) -> Rect {
    let ([x, y], [width, height]) = (node.corner, node.size);
    Rect::from_xywh(x, y, width, height)
}

pub(crate) fn paint(
    laid: Res<Laid>,
    looks: Query<Look>,
    shaped: Query<&Shaped>,
    writing: Res<Writing>,
    mut touched: ResMut<Touched>,
    mut drawing: ResMut<Drawing>,
) {
    let drawing = &mut *drawing;
    drawing.list.clear();
    drawing.scale = laid.scale;
    touched.hits.clear();
    touched.scrollers.clear();
    let around = &mut drawing.around;
    around.clear();
    for node in &laid.nodes {
        while around.last().map(|(i, _)| *i) != node.outer {
            let next = node.outer.filter(|i| around.iter().all(|(a, _)| a != i));
            match next {
                Some(next) if around.last().map(|(i, _)| *i) == laid.nodes[next].outer => {
                    let own = rect(&laid.nodes[next]);
                    let view = around.last().map_or(own, |(_, view)| own.intersect(*view));
                    let round = looks.get(laid.nodes[next].entity).ok();
                    let round = round.and_then(|l| Some(l.panel?.round)).unwrap_or(0.0);
                    drawing.list.push_rounded_clip(own, round);
                    around.push((next, view));
                }
                _ => {
                    if let Some((done, view)) = around.pop() {
                        drawing.list.pop_clip();
                        scroll_bar(&mut drawing.list, &laid.nodes[done], view, &mut touched);
                    }
                }
            }
        }
        let view = around.last().map(|(_, view)| *view);
        let Ok(look) = looks.get(node.entity) else {
            continue;
        };
        let scroller = node.outer.map(|i| laid.nodes[i].entity);
        if let Some(what) = what(&look) {
            touched.hits.push(Hit {
                entity: node.entity,
                area: rect(node),
                what,
                view,
                scroller,
            });
        }
        // The shadows and the ring of a button are a little outside of it.
        let is_seen = |view: Rect| {
            let all = rect(node).inflate(16.0, 16.0).intersect(view);
            all.width() > 0.0 && all.height() > 0.0
        };
        if !view.is_none_or(is_seen) {
            continue;
        }
        let lines = shaped.get(node.entity).ok();
        let lines = lines.and_then(|s| Some((s.lines.as_ref()?, s.width.is_some())));
        one(&mut drawing.list, node, &look, lines, &touched, &writing);
    }
    while let Some((done, view)) = around.pop() {
        drawing.list.pop_clip();
        scroll_bar(&mut drawing.list, &laid.nodes[done], view, &mut touched);
    }
}

/// What the player can do with something.
fn what(look: &LookItem<'_, '_>) -> Option<What> {
    if let Some(button) = look.button {
        return (!button.is_off).then_some(What::Button);
    }
    if let Some(field) = look.field {
        return (!field.is_off).then_some(What::Field);
    }
    if look.slider.is_some() {
        return Some(What::Slider);
    }
    if look.switch.is_some() {
        return Some(What::Switch);
    }
    let panel = look.panel?;
    panel.stops_clicks.then_some(What::Panel)
}

/// Shows how much more there is, once everything inside is drawn.
fn scroll_bar(list: &mut DisplayList, node: &Node, view: Rect, touched: &mut Touched) {
    let (r, axis) = (rect(node), node.flow());
    let mut scroller = Scroller {
        entity: node.entity,
        view,
        axis,
        rest: node.rest,
        start: 0.0,
        way: 0.0,
    };
    if node.rest > 0.0 {
        const THICK: f32 = 6.0;
        const EDGE: f32 = 10.0;
        let size = node.size[axis];
        let track = (size - 2.0 * EDGE).max(1.0);
        let long = (track * size / (size + node.rest)).max(36.0).min(track);
        let start = node.corner[axis] + EDGE;
        let at = start + (track - long) * node.by / node.rest;
        (scroller.start, scroller.way) = (start, track - long);
        let thumb = if axis == 1 {
            Rect::from_xywh(r.max.x - THICK - 5.0, at, THICK, long)
        } else {
            Rect::from_xywh(at, r.max.y - THICK - 5.0, long, THICK)
        };
        touched.hits.push(Hit {
            entity: node.entity,
            area: thumb.inflate(5.0, 5.0),
            what: What::Thumb,
            view: Some(view),
            scroller: None,
        });
        let is_held = touched.held == Some((node.entity, What::Thumb));
        let is_lit = is_held || touched.near == Some(node.entity);
        let ink = Color::WHITE.with_alpha(if is_lit { 0.6 } else { 0.3 });
        list.fill_rounded_rect(thumb, THICK / 2.0, ink);
    }
    touched.scrollers.push(scroller);
}

/// A text, and whether its lines are in their places for the whole width.
type Lines<'a> = Option<(&'a Arc<astra_text::TextLayout>, bool)>;

fn one(
    list: &mut DisplayList,
    node: &Node,
    look: &LookItem<'_, '_>,
    lines: Lines<'_>,
    touched: &Touched,
    writing: &Writing,
) {
    let r = rect(node);
    if let Some(panel) = look.panel {
        let border =
            (panel.border > 0.0).then(|| Border::new(panel.border, color(panel.border_color)));
        if panel.color[3] > 0.0 || border.is_some() {
            list.rounded_rect(r, panel.round, color(panel.color), border);
        }
    }
    if let Some(picture) = look.picture
        && let Some((image, _)) = &picture.image
    {
        list.push_rounded_clip(r, picture.round);
        list.layer(r, image.clone());
        list.pop_clip();
    }
    if let (Some(text), Some((lines, is_placed))) = (look.text, lines) {
        let free = r.width() - lines.size().width;
        let x = if is_placed { 0.0 } else { free * text.align };
        let y = (r.height() - lines.size().height) / 2.0;
        let corner = Point::new(r.x() + x, r.y() + y);
        let ink = color(text.color);
        if text.has_shadow {
            let far = (text.size * 0.05).max(1.0);
            let shadow = Color::BLACK.with_alpha(0.6 * ink.a);
            list.text(Point::new(corner.x, corner.y + far), lines, shadow);
        }
        list.text(corner, lines, ink);
    }
    if let Some(bar) = look.bar {
        let round = |r: Rect| bar.round.min(r.height() / 2.0).min(r.width() / 2.0);
        list.fill_rounded_rect(r, round(r), color(bar.back));
        let edge = (r.height() * 0.14).min(3.0);
        let inner = r.inflate(-edge, -edge);
        let part = (bar.value / bar.most.max(1e-6)).clamp(0.0, 1.0);
        if part > 0.0 {
            // Its ends are round, so it is never narrower than that.
            let wide = (inner.width() * part).max(inner.height().min(inner.width()));
            let full = Rect::from_xywh(inner.x(), inner.y(), wide, inner.height());
            list.fill_rounded_rect(full, round(inner), color(bar.color));
        }
    }
    let is_near = touched.near == Some(node.entity);
    let is_held = touched.held.is_some_and(|(e, _)| e == node.entity);
    let has_focus = touched.focus == Some(node.entity);
    // Lighter under the pointer, darker while it is pressed.
    let lit = |c: Color| match (is_held, is_near || has_focus) {
        (true, _) => c.mix(Color::BLACK.with_alpha(c.a), 0.18),
        (_, true) => c.mix(Color::WHITE.with_alpha(c.a), 0.14),
        _ => c,
    };
    let ring = |list: &mut DisplayList, r: Rect, round: f32| {
        if has_focus {
            let border = Border::new(3.0, Color::WHITE);
            list.stroke_rounded_rect(r.inflate(6.0, 6.0), round + 6.0, border);
        }
    };
    if let Some(button) = look.button {
        let round = button.round.min(r.height() / 2.0);
        let fade = if button.is_off { 0.4 } else { 1.0 };
        if !button.is_off {
            soft_shadow(list, r, round);
        }
        ring(list, r, round);
        let fill = if button.is_off {
            color(button.color)
        } else {
            lit(color(button.color))
        };
        list.fill_rounded_rect(r, round, fill.fade(fade));
        if let Some((lines, _)) = lines {
            let size = lines.size();
            let middle = r.center();
            let corner = Point::new(middle.x - size.width / 2.0, middle.y - size.height / 2.0);
            list.text(corner, lines, color(button.ink).fade(fade));
        }
    }
    if let Some(field) = look.field {
        let round = field.round.min(r.height() / 2.0);
        let fade = if field.is_off { 0.4 } else { 1.0 };
        let is_written = writing.field == Some(node.entity);
        let border = if is_written {
            Border::new(2.5, Color::WHITE.with_alpha(0.9))
        } else {
            let strong = if is_near { 0.4 } else { 0.2 };
            Border::new(1.5, Color::WHITE.with_alpha(strong * fade))
        };
        list.rounded_rect(r, round, color(field.color).fade(fade), Some(border));
        let room = field::room(r, field.size);
        let ink = color(field.ink).fade(fade);
        let editor = &writing.editor;
        let is_empty = if is_written {
            editor.display_text().is_empty()
        } else {
            field.text.is_empty()
        };
        // The hint is what the field has as its text while it is empty.
        let (lines, shift) = match (&writing.lines, lines) {
            (Some(own), _) if is_written && !is_empty => (Some(own), writing.shift),
            (_, own) => (own.map(|(lines, _)| lines), 0.0),
        };
        let high = lines.map_or(field.size * 1.2, |l| l.size().height);
        let corner = Point::new(room.min.x - shift, room.center().y - high / 2.0);
        let moved = |part: Rect| {
            let (x, y) = (corner.x + part.min.x, corner.y + part.min.y);
            Rect::from_xywh(x, y, part.width(), part.height())
        };
        list.push_clip(room.inflate(3.0, 0.0));
        if is_written && let Some(own) = &writing.lines {
            for part in own.selection_rects(editor.display_selection()) {
                list.fill_rounded_rect(moved(part), 3.0, Color::rgba(0.3, 0.55, 1.0, 0.55));
            }
            if let Some(range) = editor.composition_range() {
                for part in own.selection_rects(range) {
                    let part = moved(part);
                    let line = Rect::from_xywh(part.min.x, part.max.y - 2.0, part.width(), 2.0);
                    list.fill_rect(line, ink);
                }
            }
        }
        if let Some(lines) = lines {
            let ink = if is_empty { ink.fade(0.45) } else { ink };
            list.text(corner, lines, ink);
        }
        if is_written
            && writing.has_caret()
            && let Some(own) = &writing.lines
        {
            list.fill_rect(moved(editor.caret_rect(own, 2.0)), ink);
        }
        list.pop_clip();
    }
    if let Some(slider) = look.slider {
        let knob = r.height().min(r.width()) / 2.0;
        let [least, most] = slider.range;
        let part = ((slider.value - least) / (most - least)).clamp(0.0, 1.0);
        let part = if part.is_finite() { part } else { 0.0 };
        let (start, length) = (r.x() + knob, r.width() - 2.0 * knob);
        let at = start + length * part;
        let y = r.center().y;
        let thick = r.height() * 0.3;
        let line = |from: f32, to: f32| Rect::from_xywh(from, y - thick / 2.0, to - from, thick);
        let back = Color::WHITE.with_alpha(0.28);
        list.fill_rounded_rect(line(start, start + length), thick / 2.0, back);
        list.fill_rounded_rect(line(start, at), thick / 2.0, color(slider.color));
        let round = Rect::from_xywh(at - knob, y - knob, 2.0 * knob, 2.0 * knob);
        soft_shadow(list, round, knob);
        ring(list, round, knob);
        list.fill_rounded_rect(round, knob, lit(Color::from_hex(0xF4F6F8)));
    }
    if let Some(switch) = look.switch {
        let [wide, high] = switch_size(switch.size);
        let y = r.center().y;
        let track = Rect::from_xywh(r.x(), y - high / 2.0, wide, high);
        let round = high / 2.0;
        ring(list, track, round);
        let back = if switch.is_on {
            color(switch.color)
        } else {
            Color::from_hex(0x5A626D)
        };
        list.fill_rounded_rect(track, round, lit(back));
        let knob = round - high * 0.12;
        let at = if switch.is_on {
            track.max.x - round
        } else {
            track.x() + round
        };
        let dot = Rect::from_xywh(at - knob, y - knob, 2.0 * knob, 2.0 * knob);
        list.fill_rounded_rect(dot, knob, Color::from_hex(0xF4F6F8));
        if let Some((lines, _)) = lines {
            let corner = Point::new(
                r.x() + wide + switch.size * 0.6,
                y - lines.size().height / 2.0,
            );
            list.text(corner, lines, color(switch.ink));
        }
    }
}

fn soft_shadow(list: &mut DisplayList, r: Rect, round: f32) {
    let shadow = BoxShadow {
        offset: Vec2::new(0.0, 3.0),
        blur: 10.0,
        spread: 0.0,
        color: Color::BLACK.with_alpha(0.35),
    };
    list.box_shadow(r, CornerRadii::uniform(round), shadow);
}

/// Adds the pass once there is a GPU.
pub(crate) fn add_pass(gpu: Res<Gpu>, mut graph: ResMut<RenderGraph>) {
    let screen = graph.screen();
    // What the interface has are colours as people write them, and not amounts of light.
    let format = graph.screen_format().remove_srgb_suffix();
    let gpu = GpuContext {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    };
    let renderer = Mutex::new(Renderer::new(&gpu, format));
    let draw = move |world: &World, cx: &mut astra_engine_client::render::PassContext<'_>| {
        let drawing = world.resource::<Drawing>();
        if drawing.list.is_empty() {
            return;
        }
        let view = cx
            .view(screen)
            .texture()
            .create_view(&wgpu::TextureViewDescriptor {
                label: Some(INTERFACE_PASS),
                format: Some(format),
                ..Default::default()
            });
        let target = RenderTarget {
            view: &view,
            width: cx.size[0],
            height: cx.size[1],
        };
        let mut renderer = renderer.lock().unwrap_or_else(|e| e.into_inner());
        renderer.render_over(&gpu, cx.encoder, target, &drawing.list, drawing.scale);
    };
    graph.add(
        Pass::new(INTERFACE_PASS)
            .writes(screen)
            .after(TONE_PASS)
            .run(draw),
    );
}
