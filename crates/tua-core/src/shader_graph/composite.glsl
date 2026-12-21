vec4 tuaCompositeAlpha(vec4 a, vec4 b, float mode)
{
    float front = clamp(a.a, 0.0, 1.0);
    float back = clamp(b.a, 0.0, 1.0);
    float op = clamp(floor(mode + 0.5), 0.0, 4.0);
    float fa = op < 0.5 ? 1.0 : (op == 1.0 || op == 3.0 ? back : 1.0 - back);
    float fb = op == 1.0 || op == 2.0 ? 0.0 : 1.0 - front;
    vec2 coverage = vec2(front * fa, back * fb);
    float alpha = coverage.x + coverage.y;
    return vec4((coverage.x * a.rgb + coverage.y * b.rgb) / max(alpha, 0.0001), alpha);
}

vec4 tuaEffectMix(vec4 base, vec4 effectColor, float mask, float opacity)
{
    return mix(base, effectColor, clamp(mask * opacity, 0.0, 1.0));
}

float tuaAlphaMask(vec4 color, float threshold, float soft, float invert, out vec4 rgba)
{
    float coverage = smoothstep(threshold, threshold + max(soft, 0.0001), color.a);
    float mask = invert >= 0.5 ? 1.0 - coverage : coverage;
    rgba = vec4(color.rgb, color.a * mask);
    return mask;
}

float tuaLumaMask(vec4 color, float threshold, float soft, float invert)
{
    float y = dot(vec3(0.2126, 0.7152, 0.0722), color.rgb);
    float mask = smoothstep(threshold, threshold + max(soft, 0.0001), y);
    return invert >= 0.5 ? 1.0 - mask : mask;
}

float tuaMaskRange(float value, float low, float high, float soft, float invert)
{
    float width = max(soft, 0.0001);
    float left = min(low, high);
    float right = max(low, high);
    float mask = smoothstep(left - width, left + width, value) * (1.0 - smoothstep(right - width, right + width, value));
    return invert >= 0.5 ? 1.0 - mask : mask;
}

float tuaColorKeyMask(vec4 source, vec4 key, float tolerance, float soft, float invert, out vec4 rgba)
{
    float edge = max(tolerance, 0.0);
    float outside = smoothstep(edge, edge + max(soft, 0.0001), distance(source.rgb, key.rgb));
    float mask = invert >= 0.5 ? outside : 1.0 - outside;
    rgba = source * mask;
    return mask;
}

vec4 tuaPaletteSwap(vec4 source, vec4 fromA, vec4 toA, vec4 fromB, vec4 toB, vec4 fromC, vec4 toC, float pairs, float tolerance, float soft, float strength, out float mask)
{
    vec3 distances = vec3(distance(source.rgb, fromA.rgb), distance(source.rgb, fromB.rgb), distance(source.rgb, fromC.rgb));
    float edge = max(0.0, tolerance);
    vec3 weights = 1.0 - smoothstep(edge, edge + max(soft, 0.0001), distances);
    weights.yz *= step(vec2(1.5, 2.5), vec2(pairs));
    float total = dot(weights, vec3(1.0));
    mask = clamp(total, 0.0, 1.0) * clamp(source.a, 0.0, 1.0);
    vec4 target = (weights.x * toA + weights.y * toB + weights.z * toC) / max(total, 0.0001);
    return mix(source, vec4(target.rgb, target.a * source.a), clamp(strength * mask, 0.0, 1.0));
}

vec4 tuaGradientMap(float value, vec4 colorA, vec4 colorB)
{
    return mix(colorA, colorB, clamp(value, 0.0, 1.0));
}

float tuaMaskCombine(float a, float b, out float sum, out float greater, out float lesser, out float difference)
{
    float x = clamp(a, 0.0, 1.0);
    float y = clamp(b, 0.0, 1.0);
    sum = min(x + y, 1.0);
    greater = max(x, y);
    lesser = min(x, y);
    difference = max(x - y, 0.0);
    return x * y;
}

vec4 tuaBlendModes(vec4 base, vec4 layer, float mask, float opacity, out vec4 product, out vec4 screenColor, out vec4 overlay, out vec4 sum, out vec4 difference)
{
    vec4 a = clamp(base, 0.0, 1.0);
    vec4 b = clamp(layer, 0.0, 1.0);
    float weight = b.a * clamp(mask * opacity, 0.0, 1.0);
    float alpha = mix(a.a, max(a.a, b.a), weight);
    vec3 dark = a.rgb * b.rgb;
    vec3 light = (1.0 - a.rgb) * (1.0 - b.rgb);
    vec3 contrast = mix(2.0 * dark, 1.0 - 2.0 * light, step(vec3(0.5), a.rgb));
    product = vec4(mix(a.rgb, dark, weight), alpha);
    screenColor = vec4(mix(a.rgb, 1.0 - light, weight), alpha);
    overlay = vec4(mix(a.rgb, contrast, weight), alpha);
    sum = vec4(mix(a.rgb, min(a.rgb + b.rgb, vec3(1.0)), weight), alpha);
    difference = vec4(mix(a.rgb, abs(a.rgb - b.rgb), weight), alpha);
    return vec4(mix(a.rgb, b.rgb, weight), alpha);
}

vec4 tuaColorRamp(float value, vec4 low, vec4 mid, vec4 high, float midpoint)
{
    float pivot = clamp(midpoint, 0.0001, 0.9999);
    float t = clamp(value, 0.0, 1.0);
    return t < pivot ? mix(low, mid, t / pivot) : mix(mid, high, (t - pivot) / (1.0 - pivot));
}
