vec4 tuaTextureStrength(vec4 color, float power, float strength)
{
    float alpha = pow(clamp(color.a, 0.0, 1.0), 1.0 + max(power, 0.0001));
    return vec4(color.rgb * strength, alpha);
}

vec4 tuaOpacity2D(vec4 color, float opacity)
{
    return vec4(color.rgb, color.a * clamp(opacity, 0.0, 1.0));
}

vec2 tuaCenteredUV(vec2 uv, out float dist)
{
    vec2 delta = uv - 0.5;
    dist = length(delta);
    return delta;
}

float tuaFresnel2D(vec2 uv, float power, float intensity)
{
    float radius = min(length(uv - 0.5) * 2.0, 1.0);
    return clamp(pow(radius, max(power, 0.0001)) * intensity, 0.0, 1.0);
}

vec4 tuaOutline2D(vec4 color, vec2 uv, float thick, vec4 outline, Image sprite)
{
    vec2 strideUV = max(fwidth(uv), vec2(0.000001)) * max(thick, 0.0);
    float neighbor = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            if (x != 0 || y != 0) {
                vec2 p = uv + vec2(float(x), float(y)) * strideUV;
                float inside = all(equal(clamp(p, 0.0, 1.0), p)) ? 1.0 : 0.0;
                neighbor = max(neighbor, Texel(sprite, p).a * inside);
            }
        }
    }
    float a = clamp(color.a, 0.0, 1.0);
    float border = smoothstep(0.001, 0.5, neighbor) * outline.a;
    vec3 rgb = mix(outline.rgb, color.rgb, smoothstep(0.18, 0.92, a));
    return thick <= 0.0 ? color : vec4(rgb, a + (1.0 - a) * border);
}

vec2 tuaWaveDistort(vec2 uv, float time, float amp, float freq, float speed)
{
    vec2 phase = (uv + time * speed) * freq;
    return uv + amp * vec2(sin(phase.y), 0.35 * cos(phase.x));
}

vec2 tuaWaterDisplace(vec2 uv, float time, float speed, float amp, float scale)
{
    vec2 p = uv * max(scale, 0.0001) + time * speed * vec2(1.0, 0.73);
    vec2 cell = floor(p);
    vec2 w = smoothstep(vec2(0.0), vec2(1.0), fract(p));
    vec4 x = cell.x + vec4(0.0, 1.0, 0.0, 1.0);
    vec4 y = cell.y + vec4(0.0, 0.0, 1.0, 1.0);
    vec4 seed = mod(x * 37.0 + y * 71.0, 251.0);
    vec4 a = fract((seed * seed + 13.0 * seed) / 251.0);
    vec4 b = fract((seed * seed * 3.0 + 23.0 * seed + 81.0) / 251.0);
    vec4 weights = vec4(1.0 - w.x, w.x, 1.0 - w.x, w.x) * vec4(1.0 - w.y, 1.0 - w.y, w.y, w.y);
    return uv + (2.0 * vec2(dot(a, weights), dot(b, weights)) - 1.0) * amp;
}

vec4 tuaMaskedWaterDisplace(vec4 color, vec2 uv, float time, float speed, float amp, float scale, float mask, Image sprite)
{
    vec2 sampleUV = tuaWaterDisplace(uv, time, speed, amp, scale);
    vec4 displaced = Texel(sprite, sampleUV);
    return min(displaced.a, color.a) < mask ? color : displaced;
}

vec2 tuaWaterNoiseUV(vec2 uv, float time, float noiseWidth, float spriteWidth, float speed)
{
    float repeats = spriteWidth / max(noiseWidth, 0.0001);
    return fract((uv + speed * time) * repeats);
}

vec2 tuaWaterDisplaceV2(vec2 uv, vec4 noiseColor, float amp)
{
    vec2 direction = noiseColor.rg - 0.7071 * noiseColor.b;
    return uv + (2.0 * direction - 1.0) * amp;
}

vec4 tuaDissolve2D(vec4 color, vec2 uv, float cut, float soft, vec4 edge)
{
    vec2 p = fract(uv * vec2(97.31, 103.17));
    p += dot(p, p.yx + 19.19);
    float noiseValue = fract(p.x * p.y);
    float coverage = smoothstep(cut, cut + max(soft, 0.0001), noiseValue);
    float glow = smoothstep(cut, cut + 0.035, noiseValue) - smoothstep(cut + 0.035, cut + 0.09, noiseValue);
    return vec4(mix(color.rgb, edge.rgb, glow), coverage * color.a);
}

vec4 tuaHitFlash(vec4 color, vec4 flash, float amount)
{
    return vec4(mix(color.rgb, flash.rgb, clamp(amount, 0.0, 1.0)), color.a);
}

vec4 tuaVignette(vec4 color, vec2 uv, float power, float soft)
{
    float fade = smoothstep(clamp(soft, 0.0, 0.706), 0.707, length(uv - 0.5));
    return vec4(color.rgb * clamp(1.0 - power * fade, 0.0, 1.0), color.a);
}

vec2 tuaPixelate(vec2 uv, float amount)
{
    vec2 grid = max(love_ScreenSize.xy / max(1.0, amount), vec2(1.0));
    return floor(uv * grid) / grid;
}

vec4 tuaChromaticAberration(vec2 uv, float amount, vec2 offset, Image sprite)
{
    vec2 radial = uv - 0.5 - offset;
    float radius = length(radial);
    vec2 shift = radius > 0.0001 ? radial * (amount / radius) : vec2(0.0);
    vec4 color = Texel(sprite, uv);
    color.r = Texel(sprite, uv + shift).r;
    color.b = Texel(sprite, uv - shift).b;
    return color;
}

vec4 tuaScanlines(vec4 color, vec2 uv, float lines, float strength)
{
    float visible = 1.0 - smoothstep(0.35, 0.5, fwidth(uv.y) * lines);
    float gap = 0.5 + 0.5 * cos(fract(uv.y * lines) * 6.2831853);
    return vec4(color.rgb * (1.0 - strength * gap * visible), color.a);
}

vec4 tuaNormalLight(vec4 color, vec4 normalColor, vec2 uv, vec2 lightPosition, float height, float radius, vec4 light, float ambient, float shine, vec2 bump)
{
    vec3 map = normalColor.rgb * 2.0 - 1.0;
    vec3 normal = normalize(vec3(map.x * bump.x, -map.y * bump.y, max(map.z, 0.0) + 0.0001));
    vec2 toLight = lightPosition - uv;
    vec3 direction = normalize(vec3(toLight, max(height, 0.0001)));
    float fade = 1.0 - smoothstep(0.0, max(radius, 0.0001), length(toLight));
    float diffuse = max(dot(normal, direction), 0.0);
    vec3 halfway = normalize(direction + vec3(0.0, 0.0, 1.0));
    float glint = pow(max(dot(normal, halfway), 0.0), 24.0) * shine;
    vec3 lit = light.rgb * fade;
    return vec4(color.rgb * (ambient + lit * diffuse) + lit * glint, color.a);
}

vec2 tuaDistortionUV(vec2 uv, vec4 push, float strength)
{
    return uv + (push.rg * 2.0 - 1.0) * push.a * strength;
}
