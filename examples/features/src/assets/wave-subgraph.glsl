// Open either tuaGain call in Shader Graph. The factor controls both uses.
extern number time;

float tuaGain(float value)
{
    return value * 0.75;
}

vec4 effect(vec4 color, Image texture, vec2 texture_coords, vec2 screen_coords)
{
    vec2 uv = texture_coords;
    uv.x += sin(uv.y * tuaGain(20.0) + time) * tuaGain(0.01);
    return Texel(texture, uv) * color;
}
