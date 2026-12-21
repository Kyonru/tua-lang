vec4 tuaDesaturate(vec4 color, float amount)
{
    float gray = dot(color.rgb, vec3(0.299, 0.587, 0.114));
    return vec4(mix(color.rgb, vec3(gray), amount), color.a);
}

vec4 tuaHueShift(vec4 color, float shift)
{
    vec3 axis = vec3(0.57735026919);
    vec3 gray = vec3(dot(color.rgb, vec3(0.33333333333)));
    vec3 chroma = color.rgb - gray;
    float angle = shift * 6.28318530718;
    return vec4(gray + cos(angle) * chroma + sin(angle) * cross(axis, chroma), color.a);
}

vec4 tuaInvertColor(vec4 color, float amount)
{
    return vec4(mix(color.rgb, 1.0 - color.rgb, clamp(amount, 0.0, 1.0)), color.a);
}

vec4 tuaContrast(vec4 color, float amount)
{
    return vec4(0.5 + (color.rgb - 0.5) * amount, color.a);
}

vec4 tuaPosterizeColor(vec4 color, float steps)
{
    float levels = max(steps, 1.0);
    return vec4(floor(levels * color.rgb) / levels, color.a);
}

vec4 tuaMultiplyColor(vec4 a, vec4 b)
{
    return a * b;
}

vec4 tuaBlendAdd(vec4 a, vec4 b)
{
    return clamp(a + b, 0.0, 1.0);
}

vec4 tuaBlendScreen(vec4 a, vec4 b)
{
    return vec4(a.rgb + b.rgb - a.rgb * b.rgb, max(a.a, b.a));
}

vec4 tuaBlendOverlay(vec4 a, vec4 b)
{
    vec3 dark = 2.0 * a.rgb * b.rgb;
    vec3 light = 1.0 - 2.0 * (1.0 - a.rgb) * (1.0 - b.rgb);
    return vec4(mix(dark, light, step(vec3(0.5), a.rgb)), max(a.a, b.a));
}

vec4 tuaBrightness(vec4 color, float amount)
{
    return vec4(clamp(color.rgb * max(0.0, amount), 0.0, 1.0), color.a);
}

vec4 tuaGammaCorrect(vec4 color, float gamma)
{
    vec3 exponent = vec3(1.0 / max(gamma, 0.0001));
    return vec4(pow(clamp(color.rgb, 0.0001, 1.0), exponent), color.a);
}

vec4 tuaLabColorConvert(vec4 color, float fromSpace, float toSpace)
{
    vec3 white = vec3(0.95047, 1.0, 1.08883);
    vec3 lab = color.rgb;
    if (fromSpace < 0.5) {
        mat3 toXYZ = mat3(0.4124564, 0.2126729, 0.0193339,
                         0.3575761, 0.7151522, 0.1191920,
                         0.1804375, 0.0721750, 0.9503041);
        vec3 xyz = (toXYZ * clamp(color.rgb, 0.0, 1.0)) / white;
        vec3 curve = mix((841.0 / 108.0) * xyz + 4.0 / 29.0,
                         pow(xyz, vec3(1.0 / 3.0)), step(vec3(0.008856452), xyz));
        lab = vec3(116.0 * curve.y - 16.0, 500.0 * (curve.x - curve.y), 200.0 * (curve.y - curve.z));
    } else if (fromSpace >= 1.5) {
        lab.yz = color.g * vec2(cos(color.b), sin(color.b));
    }
    if (toSpace < 0.5) {
        mat3 toRGB = mat3(3.2404542, -0.9692660, 0.0556434,
                        -1.5371385, 1.8760108, -0.2040259,
                        -0.4985314, 0.0415560, 1.0572252);
        vec3 f = vec3(lab.y / 500.0, 0.0, -lab.z / 200.0) + (lab.x + 16.0) / 116.0;
        vec3 xyz = white * mix((108.0 / 841.0) * (f - 4.0 / 29.0), f * f * f, step(vec3(6.0 / 29.0), f));
        return vec4(clamp(toRGB * xyz, 0.0, 1.0), color.a);
    }
    if (toSpace >= 1.5) {
        float chroma = length(lab.yz);
        float hue = chroma < 0.0001 ? 0.0 : atan(lab.z, lab.y);
        return vec4(lab.x, chroma, hue, color.a);
    }
    return vec4(lab, color.a);
}

vec4 tuaLabComplementary(vec4 color)
{
    vec4 lab = tuaLabColorConvert(color, 0.0, 1.0);
    return tuaLabColorConvert(vec4(lab.x, -lab.yz, lab.a), 1.0, 0.0);
}

vec4 tuaLabSplitScheme(vec4 color, float angle, out vec4 minusAngle)
{
    vec4 lch = tuaLabColorConvert(color, 0.0, 2.0);
    vec4 offset = vec4(0.0, 0.0, radians(angle), 0.0);
    minusAngle = tuaLabColorConvert(lch - offset, 2.0, 0.0);
    return tuaLabColorConvert(lch + offset, 2.0, 0.0);
}

vec4 tuaLabDualScheme(vec4 color, float angle, out vec4 opposite, out vec4 oppositePlus)
{
    vec4 lch = tuaLabColorConvert(color, 0.0, 2.0);
    vec4 offset = vec4(0.0, 0.0, radians(angle), 0.0);
    vec4 across = lch + vec4(0.0, 0.0, 3.141592654, 0.0);
    opposite = tuaLabColorConvert(across, 2.0, 0.0);
    oppositePlus = tuaLabColorConvert(across + offset, 2.0, 0.0);
    return tuaLabColorConvert(lch + offset, 2.0, 0.0);
}
