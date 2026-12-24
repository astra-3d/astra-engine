// How the plain kind of material looks: a colour and three textures.
fn surface(at: Pixel) -> Surface {
    let material = materials[at.material];
    let texel = textureSample(textures[material.texture], texture_sampler, at.uv);
    let map = textureSample(textures[material.roughness_metallic_texture], texture_sampler, at.uv);
    let near_x = dpdx(at.near);
    let near_y = dpdy(at.near);
    let uv_x = dpdx(at.uv);
    let uv_y = dpdy(at.uv);
    var out: Surface;
    out.color = material.base_color.rgb * texel.rgb;
    out.roughness = material.roughness * map.g;
    out.metallic = material.metallic * map.b;
    out.normal = at.normal;
    if material.normal_texture != 0u {
        let bumps = look_up_at(material.normal_texture, at.uv, uv_x, uv_y).rg;
        out.normal = turned(at.normal, near_x, near_y, uv_x, uv_y, normal_in(bumps, material.normal_strength));
    }
    out.light = vec3f();
    out.opacity = material.base_color.a * texel.a;
    return out;
}
