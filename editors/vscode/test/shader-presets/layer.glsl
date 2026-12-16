vec4 effect(vec4 tint, Image sprite, vec2 uv, vec2 screen)
{
    vec4 filtered = Texel(sprite, /* retained */ uv);
    vec4 original = Texel(sprite, uv);
    return mix(filtered, original, 0.25) * tint;
}
