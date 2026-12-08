extern vec2 viewport;

vec4 effect(vec4 color, Image image, vec2 uv, vec2 pixel)
{
  vec2 p = pixel / viewport;
  vec3 high = vec3(0.055, 0.10, 0.23);
  vec3 horizon = vec3(0.46, 0.68, 0.82);
  vec3 low = vec3(0.19, 0.33, 0.52);
  vec3 sky = mix(high, horizon, smoothstep(0.0, 0.56, p.y));
  sky = mix(sky, low, smoothstep(0.55, 1.0, p.y));
  vec2 glow = (p - vec2(0.77, 0.34)) * vec2(viewport.x / viewport.y, 1.0);
  float distance = length(glow);
  sky += vec3(0.34, 0.25, 0.11) * exp(-distance * 6.0);
  sky = mix(sky, vec3(0.99, 0.88, 0.65), 1.0 - smoothstep(0.038, 0.043, distance));
  return vec4(sky, 1.0);
}
