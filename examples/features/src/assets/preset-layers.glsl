// The two Wave calls share code but keep independent settings.
// Change the second strength from 0.006 to 0.018 to ripple the reflection.
extern number time;

vec2 tuaWaveDistort(vec2 uv, float time, float amp, float freq, float speed)
{
    vec2 phase = (uv + time * speed) * freq;
    return uv + amp * vec2(sin(phase.y), 0.35 * cos(phase.x));
}

vec4 tuaPresetWave(Image tex, vec2 uv, float clockTime, float strength, float frequency, float speed)
{
    vec2 q = tuaWaveDistort(uv, clockTime, strength, frequency, speed);
    return Texel(tex, q);
}

vec4 effect(vec4 tint, Image image, vec2 uv, vec2 screen)
{
    // Frame one astronaut from the sprite sheet, then mirror its UVs.
    vec2 center = vec2(0.5, 0.795);
    vec2 p = uv - vec2(0.5, 0.39);
    vec2 reflected = vec2(p.x, 0.25 - (uv.y - 0.64) * 1.55);
    vec4 sky = tuaPresetWave(image, center + p * 0.22, time, 0.0006, 16.0, 0.12);
    vec4 reflection = tuaPresetWave(image, center + reflected * 0.22, time, 0.006, 180.0, 0.015);
    float sun = 1.0 - smoothstep(0.336, 0.34, length(p));
    vec3 dusk = mix(vec3(0.08, 0.05, 0.22), vec3(0.96, 0.35, 0.34), smoothstep(0.0, 0.72, uv.y));
    vec3 disk = mix(vec3(1.0, 0.93, 0.68), vec3(1.0, 0.35, 0.16), uv.y);
    vec3 backdrop = mix(dusk, disk, sun);
    float crop = 1.0 - step(0.29, max(abs(p.x), abs(p.y)));
    vec3 above = mix(backdrop, sky.rgb, sky.a * crop);
    float ripple = 0.012 * sin(uv.y * 152.0 - time * 2.0);
    float path = 1.0 - smoothstep(0.33, 0.35, length(vec2(p.x + ripple, reflected.y)));
    vec3 lake = mix(vec3(0.12, 0.1, 0.35), vec3(0.94, 0.37, 0.4), path);
    float surface = 1.0 - step(0.27, max(abs(reflected.x), abs(reflected.y)));
    vec3 water = mix(lake, reflection.rgb * vec3(0.8, 0.75, 1.0), reflection.a * surface);
    vec3 below = mix(water, vec3(0.02, 0.04, 0.17), smoothstep(0.51, 1.0, uv.y));
    return vec4(mix(above, below, smoothstep(0.637, 0.643, uv.y)), 1.0) * tint;
}
