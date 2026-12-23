#pragma language glsl3

extern float clockTime;
extern float attention;
extern float suspicion;

vec4 effect(vec4 tint, Image scene, vec2 uv, vec2 pixel) {
    vec4 color = Texel(scene, uv);
    vec2 offset = uv * 2.0 - 1.0;
    float edge = smoothstep(0.38, 1.34, length(offset));
    float pulse = 0.86 + 0.14 * sin(clockTime * 6.0);
    float pressure = attention * edge * pulse;
    vec3 warning = mix(vec3(0.98, 0.38, 0.08), vec3(0.92, 0.04, 0.09), suspicion);
    vec3 shaded = mix(color.rgb * (1.0 - 0.18 * pressure), warning * color.a, 0.62 * pressure);
    return vec4(shaded, color.a) * tint;
}
