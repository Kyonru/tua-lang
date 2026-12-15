float tuaHalftoneMono(float base, vec2 uv, vec2 offset, float scale, float mode)
{
    float level = clamp(base, 0.0, 1.0);
    float norm2 = dot(offset, offset);
    vec2 axis = offset * (max(scale, 0.0) / max(norm2, 0.00000001));
    vec2 screen = vec2(dot(uv, axis), dot(uv, vec2(-axis.y, axis.x)));
    vec2 density = fwidth(screen);
    float footprint = max(density.x, density.y);
    vec2 p = abs(fract(screen + 0.5) - 0.5);
    float distance2 = dot(p, p);
    vec2 opposite = 0.5 - p;
    float blend = distance2 / max(distance2 + dot(opposite, opposite), 0.00001);
    float disc = sqrt(distance2) - sqrt((1.0 - level) / 3.12);
    float square = max(p.x, p.y) - 0.5 * sqrt(1.0 - level);
    float edge = mode < 0.5 ? disc : (mode < 1.5 ? 0.5 * (blend + level - 1.0) : square);
    float aa = max(0.00001, 0.5 * footprint);
    float coverage = smoothstep(-aa, aa, edge);
    if (level == 0.0 || level == 1.0 || norm2 < 0.00000001 || scale <= 0.0) return level;
    return mix(coverage, level, smoothstep(0.5, 1.0, footprint));
}

vec4 tuaHalftoneColor(vec4 color, vec2 uv, vec2 offsetR, vec2 offsetG, vec2 offsetB, float scale, float mode)
{
    float r = tuaHalftoneMono(color.r, uv, offsetR, scale, mode);
    float g = tuaHalftoneMono(color.g, uv, offsetG, scale, mode);
    float b = tuaHalftoneMono(color.b, uv, offsetB, scale, mode);
    return vec4(r, g, b, color.a);
}
