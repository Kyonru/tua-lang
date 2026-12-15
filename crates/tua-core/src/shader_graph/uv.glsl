vec2 tuaTilingOffset(vec2 uv, vec2 tiling, vec2 offset)
{
    return uv * tiling + offset;
}

vec2 tuaRotateUV(vec2 uv, float angle)
{
    float c = cos(angle);
    float s = sin(angle);
    return mat2(c, s, -s, c) * (uv - 0.5) + 0.5;
}

vec2 tuaTwirlUV(vec2 uv, float strength)
{
    vec2 p = uv - 0.5;
    float turn = strength * max(1.0 - 2.0 * length(p), 0.0);
    float c = cos(turn);
    float s = sin(turn);
    return mat2(c, s, -s, c) * p + 0.5;
}

vec2 tuaPolarCoordinates(vec2 uv)
{
    vec2 p = uv - 0.5;
    float radius = length(p);
    float angle = radius > 0.0 ? atan(p.y, p.x) : 0.0;
    return vec2(radius * 2.0, 0.5 + angle / 6.28318530718);
}

vec2 tuaZoomUV(vec2 uv, float zoom)
{
    return 0.5 + (uv - 0.5) * max(zoom, 0.0001);
}

vec2 tuaFlipUV(vec2 uv, out vec2 flipY, out vec2 flipXY)
{
    flipY = vec2(uv.x, 1.0 - uv.y);
    flipXY = 1.0 - uv;
    return vec2(flipXY.x, uv.y);
}
