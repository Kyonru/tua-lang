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

float tuaPixelRay(vec2 uv, vec2 position, vec2 direction)
{
    vec2 normal = vec2(-direction.y, direction.x);
    float dx = dot(normal, dFdx(uv));
    float dy = dot(normal, dFdy(uv));
    float stepSize = abs(dx) >= abs(dy) ? dx : dy;
    if (stepSize == 0.0) return 0.0;
    float offset = dot(normal, position - uv) / stepSize;
    return floor(offset + 0.5) == 0.0 ? 1.0 : 0.0;
}

float tuaPixelRays(vec2 uv, vec2 position, vec2 direction, float width)
{
    vec2 normal = vec2(-direction.y, direction.x) / max(length(direction), 0.0000001);
    float pitch = max(width, 0.0001);
    float row = floor(dot(uv - position, normal) / pitch + 0.5);
    return tuaPixelRay(uv, position + row * pitch * normal, direction);
}

float tuaPixelLine(vec2 uv, vec2 a, vec2 b)
{
    vec2 dx = dFdx(uv);
    vec2 dy = dFdy(uv);
    float endpoints = max(tuaPixelPoint(uv, a), tuaPixelPoint(uv, b));
    vec2 delta = b - a;
    vec2 normal = vec2(-delta.y, delta.x);
    vec2 across = abs(dot(normal, dx)) >= abs(dot(normal, dy)) ? dx : dy;
    float span = dot(normal, across);
    if (span == 0.0) return endpoints;
    float offset = dot(normal, a - uv) / span;
    float along = dot(uv + offset * across - a, delta);
    bool hit = floor(offset + 0.5) == 0.0 && along >= 0.0 && along <= dot(delta, delta);
    return hit ? 1.0 : endpoints;
}

float tuaPixelLines(vec2 uv, vec2 a, vec2 b, float width)
{
    vec2 delta = b - a;
    vec2 normal = vec2(-delta.y, delta.x) / max(length(delta), 0.0000001);
    float pitch = max(width, 0.0001);
    vec2 shift = normal * pitch * floor(dot(uv - a, normal) / pitch + 0.5);
    return tuaPixelLine(uv, a + shift, b + shift);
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

float tuaPixelPolygon(vec2 uv, vec2 center, float radius, float sides, float angle)
{
    vec2 p = uv - center;
    float sector = 6.28318530718 / max(3.0, floor(sides + 0.5));
    float heading = dot(p, p) > 0.0 ? atan(p.y, p.x) : 0.0;
    float rotation = radians(angle);
    float edge = rotation + sector * floor((heading - rotation) / sector + 0.5);
    vec2 normal = vec2(cos(edge), sin(edge));
    float hit = tuaPixelRay(uv, center + normal * radius, vec2(-normal.y, normal.x));
    return radius > 0.0 ? hit : 0.0;
}
