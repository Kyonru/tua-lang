// Select both calls that initialize a and b, then choose Extract selection.
extern number time;

float signalA(float v)
{
    return sin(v + time) * 0.5 + 0.5;
}

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float x = uv.x;
    float y = uv.y;
    float a = signalA(x);
    float b = cos(y);
    return vec4(a, b, 0.0, 1.0);
}
