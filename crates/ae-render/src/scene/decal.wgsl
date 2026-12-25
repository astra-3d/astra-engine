// Stickers, stains and holes that lie on other things. The mesh is a box, and the surface is drawn
// on whatever solid thing is in it. One sees it from above, along the y axis of the box.

// Where the solid thing at a pixel is, from the camera.
fn solid_place(pixel: vec2i) -> vec4f {
    let size = vec2i(textureDimensions(solid_depth));
    let at = clamp(pixel, vec2i(), size - 1);
    let depth = textureLoad(solid_depth, at, 0);
    let on = (vec2f(at) + 0.5) / vec2f(size) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    let m = view.view_projection;
    let right = vec3f(m[0].x, m[1].x, m[2].x);
    let up = vec3f(m[0].y, m[1].y, m[2].y);
    let ahead = vec3f(m[0].w, m[1].w, m[2].w);
    let way = ahead + right * (on.x / dot(right, right)) + up * (on.y / dot(up, up));
    return vec4f(way * (m[3].z / max(depth, 1e-12)), depth);
}

// How the place changes to one side. At the edge of a thing, the pixel on the other side counts.
fn change_to(here: vec4f, pixel: vec2i, step: vec2i) -> vec3f {
    let a = solid_place(pixel + step);
    let b = solid_place(pixel - step);
    if abs(a.w - here.w) < abs(b.w - here.w) {
        return a.xyz - here.xyz;
    }
    return here.xyz - b.xyz;
}

@fragment
fn decal(in: VertexOut) -> @location(0) vec4f {
    let pixel_ = vec2i(in.position.xy);
    let here = solid_place(pixel_);
    let thing = in.material_and_thing.y;
    let instance = instances[thing];
    let middle = place(instance, sectors[instance.sector], vec3f(), view.camera);
    // In metres along the axes of the box, and as parts of it.
    let own = to_own(thing, here.xyz - middle);
    let part = own / scale_of(instance) + 0.5;
    let is_in = here.w > 0.0 && all(part >= vec3f()) && all(part <= vec3f(1.0));
    let across = change_to(here, pixel_, vec2i(1, 0));
    let down = change_to(here, pixel_, vec2i(0, 1));
    var at = pixel(in);
    at.near = here.xyz;
    at.world = view.origin + here.xyz;
    at.far = length(here.xyz);
    at.eye = -here.xyz / max(at.far, 1e-30);
    at.normal = length_one(cross(down, across));
    at.normal *= select(-1.0, 1.0, dot(at.normal, at.eye) >= 0.0);
    at.own = own;
    at.uv = part.xz;
    let looks = surface(at);
    if !is_in {
        discard;
    }
    let up = from_own(thing, vec3f(0.0, 1.0, 0.0));
    // Not smeared over the sides of things.
    let facing = smoothstep(0.1, 0.4, dot(length_one(up), at.normal));
    let light = lit(at, looks, here.xyz);
    return vec4f(light, clamp(looks.opacity, 0.0, 1.0) * facing);
}
