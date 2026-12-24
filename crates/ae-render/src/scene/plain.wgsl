// How the plain kind of material looks: a colour and two textures.
fn surface(at: Pixel) -> Surface {
    let material = materials[at.material];
    let texel = textureSample(textures[material.texture], texture_sampler, at.uv);
    let map = textureSample(textures[material.roughness_metallic_texture], texture_sampler, at.uv);
    var out: Surface;
    out.color = material.base_color.rgb * texel.rgb;
    out.roughness = material.roughness * map.g;
    out.metallic = material.metallic * map.b;
    out.normal = at.normal;
    out.light = vec3f();
    out.opacity = 1.0;
    return out;
}
