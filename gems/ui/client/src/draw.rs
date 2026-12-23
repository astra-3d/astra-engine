//! From places to pixels.

use std::sync::{Arc, Mutex};

use astra_core::{Color, CornerRadii, Point, Rect, Vec2};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{TONE_PASS, wgpu};
use astra_render::{Border, BoxShadow, DisplayList, GpuContext, RenderTarget, Renderer};

use crate::layout::{Laid, Look, LookItem, Node, Shaped, switch_size};
use crate::touch::{Hit, Touched, What};

/// The name of the pass that draws the interface over the finished picture.
pub const INTERFACE_PASS: &str = "interface";

/// What the pass draws.
#[derive(Resource, Default)]
pub(crate) struct Drawing {
    list: DisplayList,
    scale: f32,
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
    mut touched: ResMut<Touched>,
    mut drawing: ResMut<Drawing>,
) {
    let drawing = &mut *drawing;
    drawing.list.clear();
    drawing.scale = laid.scale;
    touched.hits.clear();
    for node in &laid.nodes {
        let Ok(look) = looks.get(node.entity) else {
            continue;
        };
        let lines = shaped.get(node.entity).ok();
        let lines = lines.and_then(|s| Some((s.lines.as_ref()?, s.width.is_some())));
        one(&mut drawing.list, node, &look, lines, &mut touched);
    }
}

/// A text, and whether its lines are in their places for the whole width.
type Lines<'a> = Option<(&'a Arc<astra_text::TextLayout>, bool)>;

fn one(
    list: &mut DisplayList,
    node: &Node,
    look: &LookItem<'_, '_>,
    lines: Lines<'_>,
    touched: &mut Touched,
) {
    let r = rect(node);
    let mut hit = |what| {
        touched.hits.push(Hit {
            entity: node.entity,
            area: r,
            what,
        });
    };
    if let Some(panel) = look.panel {
        if panel.stops_clicks {
            hit(What::Panel);
        }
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
            touched.hits.push(Hit {
                entity: node.entity,
                area: r,
                what: What::Button,
            });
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
    if let Some(slider) = look.slider {
        touched.hits.push(Hit {
            entity: node.entity,
            area: r,
            what: What::Slider,
        });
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
        touched.hits.push(Hit {
            entity: node.entity,
            area: r,
            what: What::Switch,
        });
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
