// Try Hue Shift in turns and Effect Mix opacity. Both keep the texture alpha.
vec4 tuaHueShift(vec4 color, float shift)
{
    vec3 axis = vec3(0.57735026919);
    vec3 gray = vec3(dot(color.rgb, vec3(0.33333333333)));
    vec3 chroma = color.rgb - gray;
    float angle = shift * 6.28318530718;
    return vec4(gray + cos(angle) * chroma + sin(angle) * cross(axis, chroma), color.a);
}

vec4 tuaEffectMix(vec4 base, vec4 effectColor, float mask, float opacity)
{
    return mix(base, effectColor, clamp(mask * opacity, 0.0, 1.0));
}

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec4 base = Texel(image, uv) * color;
    vec4 shifted = tuaHueShift(base, 0.33333333);
    float mask = smoothstep(0.2, 0.8, uv.x);
    return tuaEffectMix(base, shifted, mask, 0.85);
}
