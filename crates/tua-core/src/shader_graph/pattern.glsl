float tuaPatternZigZag(vec2 uv, vec2 widths, float wavelength, float amplitude)
{
    float phase = fract(uv.x / max(wavelength, 0.0001));
    float coord = uv.y - amplitude * (1.0 - abs(phase * 2.0 - 1.0));
    float period = max(0.0001, max(widths.x, 0.0) + max(widths.y, 0.0));
    float footprint = fwidth(coord);
    float duty = clamp(widths.x / period, 0.0, 1.0);
    float pixel = max(footprint / period, 0.001);
    vec2 ends = coord / period + 0.5 * duty + vec2(-0.5, 0.5) * pixel;
    vec2 area = floor(ends) * duty + min(fract(ends), vec2(duty));
    return clamp((area.y - area.x) / pixel, 0.0, 1.0);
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

float tuaPatternRoundWaves(vec2 uv, vec2 widths, float wavelength, float amplitude)
{
    float span = max(wavelength, 0.0001);
    float phase = fract(uv.x / span);
    float x = (fract(2.0 * phase) - 0.5) * 0.5 * span;
    float halfChord = 0.25 * span;
    float height = clamp(0.5 * amplitude, 0.0, halfChord);
    float radius = 0.5 * (halfChord * halfChord / max(height, 0.00001) + height);
    float arc = height - x * x / max(radius + sqrt(max(0.0, radius * radius - x * x)), 0.00001);
    float coord = uv.y - (phase < 0.5 ? 1.0 : -1.0) * max(0.0, arc);
    float period = max(0.0001, max(widths.x, 0.0) + max(widths.y, 0.0));
    float footprint = fwidth(coord);
    float duty = clamp(widths.x / period, 0.0, 1.0);
    float pixel = max(footprint / period, 0.001);
    vec2 ends = coord / period + 0.5 * duty + vec2(-0.5, 0.5) * pixel;
    vec2 area = floor(ends) * duty + min(fract(ends), vec2(duty));
    return clamp((area.y - area.x) / pixel, 0.0, 1.0);
}

float tuaPatternDots(vec2 uv, vec2 spacing, float offset, float radius)
{
    vec2 pitch = max(abs(spacing), vec2(0.0001));
    float row = floor(uv.y / pitch.y + 0.5);
    float nearest = length(pitch);
    for (int k = -1; k <= 1; k++) {
        float y = row + float(k);
        float dx = mod(uv.x - offset * y + 0.5 * pitch.x, pitch.x) - 0.5 * pitch.x;
        nearest = min(nearest, length(vec2(dx, uv.y - y * pitch.y)));
    }
    vec2 pixel = fwidth(uv);
    float aa = max(0.00001, 0.5 * max(pixel.x, pixel.y));
    float coverage = 1.0 - smoothstep(radius - aa, radius + aa, nearest);
    float average = min(1.0, 3.14159265 * radius * radius / (pitch.x * pitch.y));
    float density = max(pixel.x / pitch.x, pixel.y / pitch.y);
    return radius <= 0.0 ? 0.0 : mix(coverage, average, smoothstep(0.5, 1.0, density));
}

float tuaPatternSpiral(vec2 uv, vec2 widths)
{
    float period = max(0.0001, max(widths.x, 0.0) + max(widths.y, 0.0));
    float angle = dot(uv, uv) > 0.0 ? atan(uv.y, uv.x) : 0.0;
    float angularPixel = dot(abs(uv.yx), fwidth(uv)) / max(dot(uv, uv), 0.0000001);
    float coord = length(uv) - period * angle / 6.28318530718;
    float footprint = fwidth(length(uv)) + period * angularPixel / 6.28318530718;
    float duty = clamp(widths.x / period, 0.0, 1.0);
    float pixel = max(footprint / period, 0.001);
    vec2 ends = coord / period + 0.5 * duty + vec2(-0.5, 0.5) * pixel;
    vec2 area = floor(ends) * duty + min(fract(ends), vec2(duty));
    return clamp((area.y - area.x) / pixel, 0.0, 1.0);
}

float tuaPatternWhirl(vec2 uv, vec2 widths, float whirl)
{
    float period = max(0.0001, max(widths.x, 0.0) + max(widths.y, 0.0));
    float angle = dot(uv, uv) > 0.0 ? atan(uv.y, uv.x) : 0.0;
    float angularPixel = dot(abs(uv.yx), fwidth(uv)) / max(dot(uv, uv), 0.0000001);
    float coord = degrees(angle) - whirl * length(uv);
    float footprint = degrees(angularPixel) + abs(whirl) * fwidth(length(uv));
    float duty = clamp(widths.x / period, 0.0, 1.0);
    float pixel = max(footprint / period, 0.001);
    vec2 ends = coord / period + 0.5 * duty + vec2(-0.5, 0.5) * pixel;
    vec2 area = floor(ends) * duty + min(fract(ends), vec2(duty));
    return clamp((area.y - area.x) / pixel, 0.0, 1.0);
}
