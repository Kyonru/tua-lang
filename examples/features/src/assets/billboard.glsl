// Try changing Angle, Perspective and Opacity in Shader Graph.
vec2 tuaRotateUV(vec2 uv, float angle)
{
    float c = cos(angle);
    float s = sin(angle);
    return mat2(c, s, -s, c) * (uv - 0.5) + 0.5;
}

vec2 tuaBillboardUV(vec2 uv, vec2 tilt, float perspective, vec2 scale, vec2 pivot, out float mask, out float depth)
{
    vec2 localUV = (uv - pivot) / max(abs(scale), vec2(0.0001));
    depth = clamp(0.5 + dot(tilt, localUV), 0.0, 1.0);
    vec2 projected = pivot + localUV / max(0.05, 1.0 + perspective * (depth - 0.5));
    mask = all(equal(projected, clamp(projected, 0.0, 1.0))) ? 1.0 : 0.0;
    return projected;
}

vec4 tuaSpriteTextureSample(vec2 uv, float mask, Image sprite)
{
    vec4 rgba = Texel(sprite, clamp(uv, 0.0, 1.0));
    return vec4(rgba.rgb, rgba.a * clamp(mask, 0.0, 1.0));
}

vec4 tuaOpacity2D(vec4 color, float opacity)
{
    return vec4(color.rgb, color.a * clamp(opacity, 0.0, 1.0));
}

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec2 rotated = tuaRotateUV(uv, 0.12);
    float visible;
    float depth;
    vec2 projected = tuaBillboardUV(rotated, vec2(0.45, -0.25), 0.65, vec2(0.72), vec2(0.5), visible, depth);
    vec4 sprite = tuaSpriteTextureSample(projected, visible, image);
    vec4 faded = tuaOpacity2D(sprite, 0.85);
    return vec4(faded.rgb * (0.6 + depth), faded.a) * color;
}
