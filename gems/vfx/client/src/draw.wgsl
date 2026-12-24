// All positions are relative to the effect origin.
struct FillLight {
    place: vec4f,
    color: vec4f,
}
struct View {
    near: f32,
    split: u32,
    padding: vec2u,
    right: vec4f,
    up: vec4f,
    forward: vec4f,
    sun: vec4f,
    direct: vec4f,
    ambient: vec4f,
    lamps: array<FillLight, 4>,
    shade: Shade,
}
struct Owner {
    origin: vec3f,
    size: f32,
    variety: f32,
    since: f32,
    apart: f32,
    trail: f32,
    rows: u32,
    newest: u32,
    lit: u32,
    detail: f32,
    turn: vec4f,
    tint: vec3f,
    width: f32,
}
struct Span {
    owner: u32, first: u32, slot: u32, count: u32,
    path: u32, part: u32, palette: u32, lines: u32,
}

// Points and Lines share the same 32 byte stride. Keep the last word
// untyped until we know whether it holds a lifetime or two half floats.
struct Record {
    a: vec3f,
    value: f32,
    b: vec3f,
    bits: u32,
}

@group(1) @binding(0) var<uniform> view: View;
@group(1) @binding(1) var<storage, read> records: array<Record>;
@group(1) @binding(2) var<storage, read> history: array<f32>;
@group(1) @binding(3) var depths: texture_depth_2d;

@group(1) @binding(4) var<storage, read> lines: array<Record>;
@group(1) @binding(5) var<storage, read> spans: array<Span>;
@group(1) @binding(6) var<storage, read> colors: array<vec4f>;
@group(1) @binding(7) var<storage, read> owners: array<Owner>;

@group(1) @binding(8) var shadows: texture_2d<f32>;
@group(1) @binding(9) var shadow_sampler: sampler;

struct Vertex {
    @builtin(position) at: vec4f,
    @location(0) offset: vec2f,
    @location(1) @interpolate(flat) light: vec3f,
    @location(2) @interpolate(flat) length_px: f32,
    @location(3) @interpolate(flat) ends: vec2f,
    @location(4) @interpolate(flat) radius: f32,
    @location(5) @interpolate(flat) share: vec2f,
    @location(6) @interpolate(flat) reflectance: vec3f,
}

fn relative(owner: Owner, v: vec3f) -> vec3f {
    let q = owner.turn;
    let rotated = v + 2. * cross(q.xyz, cross(q.xyz, v) + q.w * v);
    return rotated + owner.origin;
}

fn eye(r: vec3f) -> vec3f {
    return vec3f(dot(r, view.right.xyz), dot(r, view.up.xyz), dot(r, view.forward.xyz));
}

fn previous(owner: Owner, base: u32, back: u32) -> vec3f {
    let row = (owner.newest + owner.rows - back) % owner.rows;
    let i = (base + row) * 3u;
    return vec3f(history[i], history[i + 1u], history[i + 2u]);
}

fn illumination(place: vec3f) -> vec3f {
    let sun = view.sun.xyz;
    let reach = sun_reaches(shadows, shadow_sampler, view.shade, sun, place);
    var result = view.ambient.rgb + view.direct.rgb * (reach * max(0., sun.y));
    for (var i = 0u; i < 4u; i++) {
        let lamp = view.lamps[i];
        let delta = place - lamp.place.xyz;
        let strength = saturate(1. - dot(delta, delta) * lamp.place.w);
        result += lamp.color.rgb * (strength * strength);
    }
    return result;
}

// Fraction of the ray inside the main cloud layer, relative to a full crossing.
// For a horizontal ray inside the layer use its thickness as the distance scale.
fn behind_clouds(place: vec3f) -> f32 {
    let layer = view.shade;
    if view.split == 0u || layer.thick <= 0. { return 0.; }
    let bottom = layer.bottom;
    let top = bottom + layer.thick;
    let overlap = max(0., min(max(place.y, 0.), top) - max(min(place.y, 0.), bottom));
    let inside = smoothstep(0., 1., min(-bottom, top));
    let horizontal = inside * (1. - smoothstep(0., layer.thick, abs(place.y)));
    return saturate(mix(overlap, length(place), horizontal) / layer.thick);
}

@vertex
fn distant(@builtin(vertex_index) corner: u32, @builtin(instance_index) instance: u32) -> Vertex {
    return project(corner % 4u, instance * 64u + corner / 4u, true);
}

@vertex
fn vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) instance: u32) -> Vertex {
    return project(corner % 4u, instance * 64u + corner / 4u, false);
}

// Choose from the original birth numbers, independent of physical pool pages.
// Keep a family together as it splits. A fork and all of its twigs fade as one.
fn contribution(detail: f32, number: u32, part: u32, bolt: bool, owner: u32) -> f32 {
    if detail >= 1. { return 1.; }
    if detail <= 0. { return 0.; }
    if bolt && part == 0u { return smoothstep(0., 0.5, detail); }
    let key = select(number >> 3u, part, bolt);
    let x = key * 0x9e3779b1u + owner * 0x27d4eb2du + 0x75b23u;
    let y = (x ^ (x >> 16u)) * 0x85ebca6bu;
    let rank = f32(y >> 8u) / 16777216.;
    // Keep the integrated weight equal to detail even for very small budgets.
    // Different owners must not all reject the same family at the same time.
    let band = min(0.2, 0.75 * min(detail, 1. - detail));
    let fade = 1. - smoothstep(detail - band, detail + band, rank);
    if part == 0u { return fade; }
    // Reduce old trail segments and secondary branches before the head.
    let age = select(min(f32(part) / 24., 1.), 1., bolt);
    return fade * smoothstep(age * 0.5, 0.5 + age * 0.5, detail);
}

fn project(corner: u32, instance: u32, far_side: bool) -> Vertex {
    let outside = Vertex(vec4f(0., 0., 2., 1.), vec2f(0.), vec3f(0.), 0., vec2f(1.), 1., vec2f(0.), vec3f(0.));
    let span_info = spans[instance / 64u];
    let lane = instance % 64u;
    if lane >= span_info.count { return outside; }
    let owner = owners[span_info.owner];
    let number = span_info.first + lane;
    let detail = contribution(owner.detail, number, span_info.part, span_info.lines != 0u, span_info.owner);
    if detail <= 0. { return outside; }
    let slot = span_info.slot + lane;
    let base = span_info.path + lane * owner.rows;
    var item: Record;
    if span_info.lines != 0u { item = lines[slot]; }
    else { item = records[slot]; }
    var start = item.a;
    var finish = item.b;
    var width = item.value * owner.width;
    var glow = vec2f(0.);
    if span_info.lines != 0u {
        if width <= 0. { return outside; }
        glow = unpack2x16float(item.bits);
    } else {
        let life = bitcast<f32>(item.bits);
        if life <= 0. || item.value >= life { return outside; }
        let age = max(0., item.value);
        let left = 1. - age / life;
        glow = vec2f(left, min(left * 8., 1.));
        width = owner.size * owner.width * weight(number, owner.variety);
        let duration = min(age, owner.trail);
        let part = span_info.part;
        if owner.rows == 0u {
            finish = start - item.b * duration;
        } else if part == 0u {
            finish = start;
        } else {
            var begin = 0.;
            if part > 1u {
                begin = owner.since + f32(part - 2u) * owner.apart;
                start = previous(owner, base, part - 2u);
            }
            let end = owner.since + f32(part - 1u) * owner.apart;
            if begin >= duration || end <= begin { return outside; }
            finish = mix(start, previous(owner, base, part - 1u), min(1., (duration - begin) / (end - begin)));
            let age_at_middle = (begin + min(end, duration)) * 0.5;
            let tail = 1. - age_at_middle / owner.trail;
            glow.y *= tail * tail;
        }
    }
    let near = view.near;
    let first = relative(owner, start);
    let last = relative(owner, finish);
    var share = vec2f(behind_clouds(first), behind_clouds(last));
    if !far_side { share = vec2f(1.) - share; }
    if all(share == vec2f(0.)) { return outside; }
    var a = eye(first);
    var b = eye(last);
    if max(a.z, b.z) <= near { return outside; }
    if a.z < near {
        let t = (near - a.z) / (b.z - a.z);
        a = mix(a, b, t);
        share.x = mix(share.x, share.y, t);
    }
    if b.z < near {
        let t = (near - b.z) / (a.z - b.z);
        b = mix(b, a, t);
        share.y = mix(share.y, share.x, t);
    }
    let focal = view.forward.w;
    let head = focal * a.xy / a.z;
    let delta = focal * b.xy / b.z - head;
    let span = length(delta);
    let along = select(vec2f(1., 0.), delta / max(span, 1e-5), span > 1e-5);
    let across = vec2f(-along.y, along.x);
    let color = colors[span_info.palette * 64u + u32(saturate(glow.x) * 63. + 0.5)];
    let real = width * color.a * focal / (a.z + b.z);
    // A cubic disc has variance r^2 / 10 along each axis. Add the variance
    // of one pixel (1/12), then preserve the integral of both caps and strip.
    let r = min(real, 128.);
    let radius = sqrt(r * r + 10. / 12.);
    let strip = span * (32. / 35.);
    // The head pays for the caps once. Every later piece contributes
    // only its strip, so splitting a path does not add a row of bright dots.
    let segment = span_info.lines != 0u || span_info.part != 0u;
    let cap = select(0.78539816 * r, 0., segment);
    let coverage = r * (cap + strip) / (radius * (0.78539816 * radius + strip));
    if span_info.lines == 0u && owner.trail > 0. {
        // Distribute a spark's energy over its track as in the editor.
        let spread = length(item.b) * owner.trail * 2. / max(width * color.a, 1e-6);
        glow.y /= 1. + min(spread, 40.) * 0.12;
    }
    let extent = max(radius, 1.);
    let offset = vec2f(select(-extent, span + extent, corner >= 2u),
                       select(-extent, extent, (corner & 1u) != 0u));
    let pixel = head + along * offset.x + across * offset.y;
    let clip = pixel * vec2f(view.right.w, view.up.w);
    let base_light = color.rgb * owner.tint * (glow.y * coverage * detail);
    var reflectance = vec3f(0.);
    var energy = vec3f(6.);
    if owner.lit != 0u && span_info.lines == 0u {
        reflectance = base_light;
        energy = illumination((first + last) * 0.5);
    }
    let light = base_light * energy;
    return Vertex(vec4f(clip, 0., 1.), offset, light, span, near / vec2f(a.z, b.z), radius, share, reflectance);
}

// A batch of plain emissive points needs no history, lamps or segment
// projection. Use the same pixel filter and soft intersection as paths.
// All three corners have the same depth and w = 1. Read reversed
// depth from the fragment position and interpolate offsets in pixels.
struct Dot {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(linear) offset: vec2f,
    @location(1) @interpolate(flat) light: vec3f,
    @location(2) @interpolate(flat) radius: f32,
}

@vertex
fn dots(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) page: u32) -> Dot {
    let outside = Dot(vec4f(0., 0., 2., 1.), vec2f(0.), vec3f(0.), 1.);
    let span = spans[page];
    let lane = vertex_id / 3u;
    if lane >= span.count { return outside; }
    let owner = owners[span.owner];
    let number = span.first + lane;
    let strength = contribution(owner.detail, number, 0u, false, span.owner);
    if strength <= 0. { return outside; }
    let item = records[span.slot + lane];
    let life = bitcast<f32>(item.bits);
    let place = eye(relative(owner, item.a));
    if life <= 0. || item.value >= life || place.z <= view.near { return outside; }
    let left = 1. - max(0., item.value) / life;
    let color = colors[span.palette * 64u + u32(saturate(left) * 63. + 0.5)];
    let width = owner.size * owner.width * weight(number, owner.variety);
    let r = min(width * color.a * view.forward.w / (2. * place.z), 128.);
    let radius = sqrt(r * r + 10. / 12.);
    let coverage = (r * r) / (radius * radius);
    // Enclose the disc and the square support of the four tiny-dot weights.
    let corners = array(vec2f(0., 2.), vec2f(-1.732051, -1.), vec2f(1.732051, -1.));
    let offset = corners[vertex_id % 3u] * max(radius, 1.414214);
    let pixel = view.forward.w * place.xy / place.z + offset;
    let clip = pixel * vec2f(view.right.w, view.up.w);
    let light = color.rgb * owner.tint * (min(left * 8., 1.) * coverage * strength) * 6.;
    return Dot(vec4f(clip, view.near / place.z, 1.), offset, light, radius);
}

@fragment
fn disc(in: Dot) -> @location(0) vec4f {
    return shade_pixel(Vertex(in.at, in.offset, in.light, 0., vec2f(in.at.z), in.radius, vec2f(1.), vec3f(0.)));
}

@fragment
fn fragment(in: Vertex) -> @location(0) vec4f {
    return shade_pixel(in);
}

fn shade_pixel(in: Vertex) -> vec4f {
    let x = clamp(in.offset.x, 0., in.length_px);
    let d = (in.offset - vec2f(x, 0.)) / in.radius;
    let falloff = max(0., 1. - dot(d, d));
    let t = x / max(in.length_px, 1e-5);
    let z = mix(in.ends.x, in.ends.y, t);
    var kernel = falloff * falloff * falloff;
    // Tiny stationary discs use four neighbouring pixel centres. The weights
    // sum to one at every subpixel location. Blend back as the disc grows.
    if in.length_px == 0. && in.radius < 1.5 {
        let w = vec2f(1.) - smoothstep(vec2f(0.), vec2f(1.), abs(in.offset));
        let tiny = w.x * w.y * 0.78539816 * in.radius * in.radius;
        kernel = mix(tiny, kernel, smoothstep(1., 1.5, in.radius));
    }
    if kernel <= 0. { discard; }
    let surface = textureLoad(depths, vec2i(in.at.xy), 0);
    if surface >= z { discard; }
    let gap = view.near * (1. / max(surface, 1e-12) - 1. / z);
    let depth = view.near / z;
    let fade = smoothstep(0., 0.1, gap) * smoothstep(view.near, view.near * 1.5, depth);
    let uv = in.at.xy * vec2f(view.right.w, view.up.w) * 0.5;
    let through = transmission(uv, depth);
    let part = mix(in.share.x, in.share.y, t);
    var incoming = in.light;
    if any(in.reflectance > vec3f(0.)) {
        let pixel = (uv - 0.5) * vec2f(2. / view.right.w, -2. / view.up.w);
        let ray = view.forward.xyz + (view.right.xyz * pixel.x + view.up.xyz * pixel.y) / view.forward.w;
        let place = ray * depth;
        var walk = lights_at(place);
        for (var n = 0u; n < 16u; n++) {
            let index = next_light(&walk);
            if index == NO_LIGHT { break; }
            incoming += in.reflectance * light_here(index, place).color;
        }
    }
    let veil = veil_left_at(vec2i(in.at.xy), z);
    let light = incoming * (fade * kernel * through * part * veil);
    return vec4f(light, saturate(max(light.x, max(light.y, light.z)) * 4.));
}
