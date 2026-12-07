#pragma language glsl3

extern float depthFar;
extern float clockTime;
extern float suspicion;
extern float halfAngle;

#ifdef VERTEX
vec4 position(mat4 projection, vec4 vertex) {
    vec4 clip = projection * vec4(vertex.xy, 0.0, 1.0);
    clip.z = (2.0 * vertex.z / depthFar - 1.0) * clip.w;
    return clip;
}
#endif

#ifdef PIXEL
vec4 effect(vec4 tint, Image image, vec2 plane, vec2 pixel) {
    float radius = length(plane);
    float angle = abs(atan(plane.y, max(plane.x, 0.0001)));
    float rim = smoothstep(halfAngle - 0.045, halfAngle - 0.006, angle);
    float fade = smoothstep(0.025, 0.14, radius) * (1.0 - smoothstep(0.88, 1.0, radius));
    float scan = 1.0 - smoothstep(0.03, 0.16, abs(fract(radius * 2.6 - clockTime * 0.9) - 0.5));
    float centerLine = 1.0 - smoothstep(0.002, 0.009, abs(plane.y));
    float opacity = (0.16 + 0.24 * rim + 0.18 * scan + 0.34 * centerLine) * fade;
    vec3 color = mix(vec3(1.0, 0.68, 0.25), vec3(1.0, 0.18, 0.07), suspicion);
    return vec4(color, opacity) * tint;
}
#endif
