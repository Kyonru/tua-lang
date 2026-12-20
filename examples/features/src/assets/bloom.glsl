extern vec2 passDirection;

vec4 tuaPresetBloom(Image tex, vec2 uv, vec2 direction, float threshold, float radius, float strength)
{
    vec2 axis = direction / max(length(direction), 0.0001);
    vec2 stride = fwidth(uv) * axis * max(radius, 0.0) / 6.0;
    // The first draw keeps the bright parts. The second sets the strength.
    float cut = threshold * abs(axis.x);
    vec3 sum = vec3(0.0);
    float total = 0.0;
    for (int i = -6; i <= 6; i++) {
        float offset = float(i) / 3.0;
        float weight = exp(-0.5 * offset * offset);
        vec4 color = Texel(tex, uv + float(i) * stride);
        vec3 light = color.rgb * color.a;
        float bright = max(light.r, max(light.g, light.b));
        sum += light * (cut > 0.0 ? max(bright - cut, 0.0) / max(bright, 0.0001) : 1.0) * weight;
        total += weight;
    }
    return vec4(sum / total * mix(1.0, strength, abs(axis.y)), 1.0);
}

vec4 effect(vec4 tint, Image image, vec2 coords, vec2 screenCoords)
{
    return tuaPresetBloom(image, coords, passDirection, 0.6, 8.0, 2.0) * tint;
}
