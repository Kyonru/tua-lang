// Follow Diff A-B to the crescent. Change the second circle's Radius to move its edge.
extern number time;

float tuaSDFCircle(vec2 uv, vec2 position, float radius)
{
    return distance(uv, position) - max(radius, 0.0);
}

float tuaSDFBoolean(float a, float b, out float intersection, out float difference)
{
    intersection = max(a, b);
    difference = max(a, -b);
    return min(a, b);
}

float tuaSDFSample(float sdf, float offset)
{
    float d = sdf - offset;
    float pixel = max(fwidth(d), 0.0000001);
    return clamp(0.5 - d / pixel, 0.0, 1.0);
}

float tuaSDFSampleStrip(float sdf, float low, float high)
{
    float pixel = max(fwidth(sdf), 0.0000001);
    float start = clamp(0.5 + (sdf - low) / pixel, 0.0, 1.0);
    float finish = clamp(0.5 + (sdf - high) / pixel, 0.0, 1.0);
    return max(start - finish, 0.0);
}

float tuaPixelCircle(vec2 uv, vec2 center, float radius)
{
    vec2 x = 0.5 * dFdx(uv);
    vec2 y = 0.5 * dFdy(uv);
    vec2 p = uv - center;
    float r2 = radius * radius;
    bvec2 left = lessThan(vec2(dot(p - x, p - x), dot(p - y, p - y)), vec2(r2));
    bvec2 right = lessThan(vec2(dot(p + x, p + x), dot(p + y, p + y)), vec2(r2));
    return radius > 0.0 && any(notEqual(left, right)) ? 1.0 : 0.0;
}

float tuaPixelPoint(vec2 uv, vec2 position)
{
    vec2 dx = dFdx(uv);
    vec2 dy = dFdy(uv);
    float det = dx.x * dy.y - dx.y * dy.x;
    if (abs(det) <= 0.000001 * length(dx) * length(dy)) return 0.0;
    vec2 delta = position - uv;
    vec2 pixel = vec2(delta.x * dy.y - delta.y * dy.x, dx.x * delta.y - dx.y * delta.x) / det;
    return all(equal(floor(pixel + 0.5), vec2(0.0))) ? 1.0 : 0.0;
}

float tuaPixelPointGrid(vec2 uv, vec2 position, float width)
{
    float pitch = max(width, 0.0001);
    vec2 point = position + floor((uv - position) / pitch + 0.5) * pitch;
    return tuaPixelPoint(uv, point);
}

vec3 night(vec2 uv, float grid, float orbit)
{
    vec2 p = uv - 0.5;
    vec2 cell = floor(uv * 15.0);
    vec2 star = fract(sin(vec2(dot(cell, vec2(29.0, 13.0)), dot(cell, vec2(71.0, 67.0)))) * 143.0);
    vec2 q = abs(fract(uv * 15.0) - 0.2 - star * 0.6);
    float flare = max(0.0, 1.0 - min(q.x + 7.0 * q.y, q.y + 7.0 * q.x) * 3.4);
    float spark = pow(star.x, 6.0) * flare * flare;
    vec3 sky = mix(vec3(0.075, 0.045, 0.19), vec3(0.025, 0.1, 0.21), uv.y);
    sky += vec3(0.17, 0.12, 0.24) * max(0.0, 1.0 - 1.5 * length(p));
    return sky + vec3(0.5, 0.8, 1.0) * (spark + 0.18 * grid + 0.38 * orbit);
}

vec3 shade(vec2 uv, vec3 sky, float sun, float moon, float light, float rim)
{
    vec3 warmth = vec3(1.0, 0.45, 0.18);
    vec3 glow = sky + warmth * 0.48 * exp(-16.0 * abs(sun));
    vec3 shadow = mix(vec3(0.07, 0.05, 0.18), vec3(0.27, 0.18, 0.46), uv.y);
    shadow += vec3(0.16, 0.22, 0.42) * exp(-40.0 * abs(moon));
    vec3 disc = mix(glow, shadow, 1.0 - smoothstep(-0.002, 0.002, moon));
    vec3 gold = mix(vec3(1.0, 0.95, 0.64), vec3(1.0, 0.33, 0.2), uv.y);
    return mix(disc, gold, light) + vec3(0.48, 0.65, 0.72) * rim;
}

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float sun = tuaSDFCircle(uv, vec2(0.5), 0.285);
    float moon = tuaSDFCircle(uv, vec2(0.57, 0.445), 0.268);
    float overlap;
    float cut;
    float silhouette = tuaSDFBoolean(sun, moon, overlap, cut);
    float crescent = tuaSDFSample(cut, 0.0);
    float rim = tuaSDFSampleStrip(silhouette, -0.0015, 0.0015);
    float orbit = tuaPixelCircle(uv, vec2(0.5), 0.392);
    float grid = tuaPixelPointGrid(uv, vec2(0.5), 0.05);
    vec3 background = night(uv, grid, orbit);
    vec3 scene = shade(uv, background, sun, moon, crescent, rim);
    vec2 satellite = vec2(0.5) + 0.392 * vec2(cos(time), sin(time));
    float beacon = tuaSDFCircle(uv, satellite, 0.016);
    float dotMask = tuaSDFSample(beacon, 0.0);
    return vec4(mix(scene, vec3(0.65, 1.0, 0.94), dotMask), 1.0) * color;
}
