extern number time;

vec4 tuaWave(Image tex, vec2 uv, float clockTime, float strength, float frequency, float speed)
{
    uv.x += sin(uv.y * frequency + clockTime * speed) * strength;
    return Texel(tex, uv);
}

vec4 effect(vec4 tint, Image image, vec2 coords, vec2 screenCoords)
{
    return tuaWave(image, coords, time, 0.025, 28.0, 2.0) * tint;
}
