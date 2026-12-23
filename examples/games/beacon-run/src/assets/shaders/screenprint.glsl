// A comic screen-print finish: a saturated ink palette with selective
// halftone shadows. The source color is sampled once at native resolution.
extern vec2 resolution;

vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen)
{
    vec3 source = Texel(texture, uv).rgb;
    float lum = dot(source, vec3(0.299, 0.587, 0.114));
    float chroma = max(source.r, max(source.g, source.b))
        - min(source.r, min(source.g, source.b));

    // Keep the palette decisive and push the saturated inks a little further.
    vec3 ink = clamp(mix(vec3(lum), source, 1.13), 0.0, 1.0);
    ink = clamp((ink - 0.5) * 1.035 + 0.5, 0.0, 1.0);

    // Restrict dots to the colored middle values. The dark framing and pale
    // lettering remain clean, even though every screen uses this same pass.
    float midtone = smoothstep(0.14, 0.27, lum)
        * (1.0 - smoothstep(0.33, 0.50, lum));
    float colored = smoothstep(0.075, 0.23, chroma);
    vec2 pixel = uv * resolution;
    // Rotate the screen pattern so it looks printed, not like a display grid.
    vec2 diagonal = vec2(pixel.x + pixel.y, pixel.y - pixel.x) * 0.70710678;
    vec2 dotCell = fract(diagonal / 6.4) - 0.5;
    float radius = mix(0.34, 0.09, lum);
    float dotInk = 1.0 - smoothstep(radius - 0.065, radius + 0.065, length(dotCell));
    vec3 shadowInk = ink * vec3(0.60, 0.65, 0.86);
    ink = mix(ink, shadowInk, midtone * colored * dotInk * 0.31);

    return vec4(ink, 1.0) * color;
}
