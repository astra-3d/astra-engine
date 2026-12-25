// Solid surfaces that mirror what is around them. They are drawn once more over themselves when the
// picture is there, and this adds what is different from the sky.

@fragment
fn mirrored(in: VertexOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    var at = pixel(in);
    if BOTH_SIDES && !is_front {
        at.normal = -at.normal;
    }
    let looks = calmed(surface(at));
    if HOLES && looks.opacity < 0.5 {
        discard;
    }
    var top: Mirrored;
    around_and_top(at, looks, &top);
    let light = from_picture(in.place, top) * haze_before_it(in.position.xy, at.far).a;
    return vec4f(light, 0.0);
}
