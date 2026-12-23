extern vec3 sunCenter;

vec4 effect(vec4 color, Image image, vec2 uv, vec2 pixel)
{
  vec2 p = pixel / love_ScreenSize.xy;
  vec3 high = vec3(0.055, 0.10, 0.23);
  vec3 horizon = vec3(0.46, 0.68, 0.82);
  vec3 low = vec3(0.19, 0.33, 0.52);
  vec3 sky = mix(high, horizon, smoothstep(0.0, 0.56, p.y));
  sky = mix(sky, low, smoothstep(0.55, 1.0, p.y));
  if (sunCenter.z > 0.0) {
    vec2 glow = (pixel - sunCenter.xy * love_ScreenSize.xy) / love_ScreenSize.y;
    float radius = length(glow);
    sky += vec3(0.34, 0.25, 0.11) * exp(-radius * 6.0);
    sky = mix(sky, vec3(0.99, 0.88, 0.65), 1.0 - smoothstep(0.038, 0.043, radius));
  }
  return vec4(sky, 1.0);
}
