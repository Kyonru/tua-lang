// Change Halftone Color's Scale to adjust the dot spacing.
extern number time;

float tuaSimpleNoise(vec2 uv)
{
    vec2 cell = mod(floor(uv * 4093.0), 289.0);
    float key = mod((34.0 * cell.x + 1.0) * cell.x + cell.y, 289.0);
    return mod((34.0 * key + 1.0) * key, 289.0) / 289.0;
}

float tuaGradientNoise(vec2 uv, float scale)
{
    vec2 p = uv * max(scale, 0.0001);
    vec2 cell = floor(p);
    vec2 weight = smoothstep(vec2(0.0), vec2(1.0), fract(p));
    float lower = mix(tuaSimpleNoise(cell), tuaSimpleNoise(cell + vec2(1.0, 0.0)), weight.x);
    float upper = mix(tuaSimpleNoise(cell + vec2(0.0, 1.0)), tuaSimpleNoise(cell + 1.0), weight.x);
    return mix(lower, upper, weight.y);
}

vec2 tuaRipple(vec2 uv, float time, float freq, float amp)
{
    return uv + vec2(amp * sin(freq * uv.y + time), 0.0);
}

float tuaPatternSineWaves(vec2 uv, vec2 widths, float wavelength, float amplitude)
{
    float angle = 6.28318530718 * uv.x / max(wavelength, 0.0001);
    float coord = uv.y - 0.5 * amplitude * sin(angle);
    float period = max(0.0001, max(widths.x, 0.0) + max(widths.y, 0.0));
    float footprint = fwidth(coord);
    float duty = clamp(widths.x / period, 0.0, 1.0);
    float pixel = max(footprint / period, 0.001);
    vec2 ends = coord / period + 0.5 * duty + vec2(-0.5, 0.5) * pixel;
    vec2 area = floor(ends) * duty + min(fract(ends), vec2(duty));
    return clamp((area.y - area.x) / pixel, 0.0, 1.0);
}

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

vec4 sunset(vec2 uv, float noise, float stripes)
{
    vec3 sky = mix(vec3(0.91, 0.24, 0.35), vec3(1.0, 0.69, 0.37), uv.y * 1.7);
    sky += (noise - 0.5) * 0.08;
    float sun = 1.0 - smoothstep(0.217, 0.22, distance(uv, vec2(0.51, 0.38)));
    sky = mix(sky, vec3(1.0, 0.92, 0.63), sun);
    float ridge = 0.49 + 0.065 * sin(uv.x * 6.0 - 1.0) + 0.035 * noise;
    vec3 land = mix(sky, vec3(0.32, 0.22, 0.38), smoothstep(ridge, ridge + 0.004, uv.y));
    float crest = 0.585 + 0.035 * sin(uv.x * 8.0 + 1.5);
    vec3 sea = mix(vec3(0.07, 0.53, 0.58), vec3(0.03, 0.11, 0.26), smoothstep(0.6, 1.0, uv.y));
    sea = mix(sea, vec3(0.54, 0.93, 0.81), stripes * (0.35 + 0.5 * noise));
    return vec4(mix(land, sea, smoothstep(crest, crest + 0.004, uv.y)), 1.0);
}

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float grain = tuaGradientNoise(uv, 8.0);
    vec2 flow = tuaRipple(uv, time, 12.0, 0.035);
    float stripes = tuaPatternSineWaves(flow, vec2(0.009, 0.044), 0.38, 0.032);
    vec4 ink = sunset(uv, grain, stripes);
    vec4 dots = tuaHalftoneColor(ink, uv, vec2(0.014, 0.0), vec2(0.012, 0.007), vec2(0.007, 0.012), 0.75, 1.0);
    return mix(ink, dots, 0.42) * color;
}
