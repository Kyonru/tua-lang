float tuaSDFLine(vec2 uv, float position, float width)
{
    return abs(uv.x - position) - 0.5 * max(width, 0.0);
}

float tuaSDFCircle(vec2 uv, vec2 position, float radius)
{
    return distance(uv, position) - max(radius, 0.0);
}

float tuaSDFRect(vec2 uv, vec2 position, float width, float height, float cornerR)
{
    vec2 d = abs(uv - position) - 0.5 * max(vec2(width, height), vec2(0.0));
    float inside = min(0.0, max(d.x, d.y));
    return inside + length(max(d, vec2(0.0))) - max(cornerR, 0.0);
}

float tuaSDFPolygon(vec2 uv, vec2 position, float radius, float sides, float cornerR)
{
    vec2 p = position - uv;
    float sector = 6.28318530718 / max(3.0, floor(sides + 0.5));
    float angle = dot(p, p) > 0.0 ? atan(p.y, p.x) : 0.0;
    float edge = sector * floor(angle / sector + 0.5);
    vec2 normal = vec2(cos(edge), sin(edge));
    float size = max(0.0, radius);
    float along = abs(dot(p, vec2(-normal.y, normal.x)));
    float pastCorner = max(0.0, along - size * tan(0.5 * sector));
    float across = dot(p, normal) - size;
    float d = pastCorner > 0.0 ? length(vec2(across, pastCorner)) : across;
    return d - max(0.0, cornerR);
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

float tuaSDFBoolean(float a, float b, out float intersection, out float difference)
{
    intersection = max(a, b);
    difference = max(a, -b);
    return min(a, b);
}

float tuaSDFSoftBoolean(float a, float b, float smoothing, out float intersection, out float difference)
{
    float merged = tuaSDFBoolean(a, b, intersection, difference);
    if (smoothing <= 0.0) return merged;
    vec2 weight = max(vec2(0.0), 1.0 - abs(vec2(a - b, a + b)) / smoothing);
    vec2 blend = 0.25 * smoothing * weight * weight;
    intersection += blend.x;
    difference += blend.y;
    return merged - blend.x;
}
