// Each frame swirls around its own center, not the center of the sheet.
extern vec4 spriteQuad;
extern number time;

vec2 tuaSpriteUV(vec2 uv, vec4 quad)
{
    vec2 size = min(quad.z, quad.w) > 0.0 ? quad.zw : vec2(1.0);
    return (uv - quad.xy) / size;
}

vec2 tuaTwirlUV(vec2 uv, float strength)
{
    vec2 p = uv - 0.5;
    float turn = strength * max(1.0 - 2.0 * length(p), 0.0);
    float c = cos(turn);
    float s = sin(turn);
    return mat2(c, s, -s, c) * p + 0.5;
}

vec2 tuaSheetUV(vec2 uv, vec4 quad, out float mask)
{
    vec2 size = min(quad.z, quad.w) > 0.0 ? quad.zw : vec2(1.0);
    vec2 inside = clamp(uv, 0.0, 1.0);
    mask = all(equal(inside, uv)) ? 1.0 : 0.0;
    return quad.xy + inside * size;
}

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec2 frame = tuaSpriteUV(uv, spriteQuad);
    vec2 swirled = tuaTwirlUV(frame, 2.5 * sin(time * 2.0));
    float inside;
    vec2 sheet = tuaSheetUV(swirled, spriteQuad, inside);
    vec4 sprite = Texel(image, sheet);
    return vec4(sprite.rgb, sprite.a * inside) * color;
}
