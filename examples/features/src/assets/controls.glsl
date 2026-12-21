// Bind noiseMap from the game. The sprite comes from love.graphics.draw.
extern Image noiseMap;
extern number time;

vec4 effect(vec4 color, Image sprite, vec2 uv, vec2 screen)
{
    const float gain = 0.125;
    vec2 offset = vec2(0.01, 0.0200);
    vec4 tint = vec4(1.2500, 0.40, 0.80, 0.7500);
    bool enabled = true;
    vec4 base = Texel(sprite, uv);
    vec4 detail = Texel(noiseMap, fract(uv + offset * time));
    return enabled ? mix(base, detail, gain + gain) * tint * color : base * color;
}
