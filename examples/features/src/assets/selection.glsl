// Copy Cosine and Sine together. In effect, reconnect phase to time.
extern number time;

float helper(float phase)
{
    return cos(sin(phase));
}

vec4 effect(vec4 color, Image texture, vec2 texture_coords, vec2 screen_coords)
{
    vec2 uv = texture_coords;
    uv.x += sin(uv.y * 20.0 + time) * 0.01;
    return Texel(texture, uv) * color;
}
