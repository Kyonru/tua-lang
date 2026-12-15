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
