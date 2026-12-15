// The cell index seeds the background. Change Angle Deg to rotate the sprites.
vec2 tuaTilingSymmetry(vec2 uv, float cellSize, float offset, float mode, out vec2 cellIndex, out vec2 cellPos)
{
    float size = max(cellSize, 0.0001);
    vec2 p = uv / size;
    vec2 localUV;
    if (mode < 0.5) {
        float row = floor(p.y + 0.5);
        vec2 shift = vec2(row * offset, 0.0);
        cellIndex = vec2(floor((uv.x - shift.x) / size + 0.5), row);
        cellPos = size * cellIndex + shift;
        localUV = uv - cellPos;
    } else if (mode < 1.5) {
        float h = p.y * 1.732050808;
        float i = floor(p.x - h) + floor(2.0 * p.x);
        float j = floor(p.x + h) + floor(h - p.x);
        cellIndex = floor((vec2(i, j) + 2.0) / 3.0);
        cellPos = size * vec2(cellIndex.x + 0.5 * cellIndex.y, 0.866025404 * cellIndex.y);
        localUV = uv - cellPos;
    } else if (mode < 2.5) {
        vec2 lattice = vec2(p.x - p.y * 0.577350269, p.y * 1.154700538);
        vec2 base = floor(lattice);
        float upper = step(1.0, dot(fract(lattice), vec2(1.0)));
        cellIndex = vec2(2.0 * base.x + upper, base.y);
        vec2 origin = vec2(base.x + 0.5 * base.y, 0.866025404 * base.y);
        cellPos = size * (origin + (1.0 + upper) * vec2(0.5, 0.288675135));
        localUV = (2.0 * upper - 1.0) * (uv - cellPos);
    } else {
        float width = size * 0.5;
        vec2 columns = 2.0 * floor(p.xx + vec2(0.5, 0.0)) + vec2(0.0, 1.0);
        vec2 dx = uv.xx - width * columns;
        vec2 y = uv.yy - 0.5 * columns;
        vec2 rows = floor(y + vec2(-dx.x, dx.y) + 0.5);
        vec2 dy = y - rows;
        bool odd = abs(dx.x + dy.x) >= width;
        cellIndex = odd ? vec2(columns.y, rows.y) : vec2(columns.x, rows.x);
        cellPos = vec2(width * cellIndex.x, 0.5 * cellIndex.x + cellIndex.y);
        vec2 delta = uv - cellPos;
        float signY = odd ? 1.0 : -1.0;
        localUV = (delta + signY * vec2(-delta.y, delta.x)) * 0.707106781;
    }
    return localUV + 0.5;
}

vec3 tuaRandomColor(vec2 seed, vec3 minHSV, vec3 maxHSV, out vec3 hsv)
{
    vec3 phase = seed.x * vec3(127.1, 269.5, 419.2) + seed.y * vec3(311.7, 183.3, 371.9);
    vec3 r = fract(sin(phase) * 43758.5453);
    vec3 span = maxHSV - minHSV;
    span = mix(span, fract(span), step(span, vec3(0.0)));
    vec3 sampleHSV = minHSV + r * span;
    hsv = vec3(fract(sampleHSV.x), clamp(sampleHSV.yz, 0.0, 1.0));
    vec3 distances = abs(fract(hsv.x + vec3(0.0, 0.666666667, 0.333333333)) * 6.0 - 3.0);
    vec3 pure = clamp(distances - 1.0, 0.0, 1.0);
    return hsv.z * mix(vec3(1.0), pure, hsv.y);
}

vec2 tuaComplexMultiply(vec2 a, vec2 b)
{
    return mat2(a.x, a.y, -a.y, a.x) * b;
}

vec4 tuaQuaternionFromAngleAxis(float angleDeg, vec3 axis)
{
    vec3 direction = length(axis) > 0.000001 ? normalize(axis) : vec3(0.0, 0.0, 1.0);
    float angle = radians(angleDeg) * 0.5;
    return vec4(direction * sin(angle), cos(angle));
}

vec3 tuaQuaternionRotateVector(vec3 v, vec4 q)
{
    vec4 rotation = length(q) > 0.000001 ? normalize(q) : vec4(0.0, 0.0, 0.0, 1.0);
    vec3 delta = 2.0 * cross(rotation.xyz, v);
    return v + rotation.w * delta + cross(rotation.xyz, delta);
}

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec2 cell;
    vec2 center;
    vec2 tile = tuaTilingSymmetry(uv - 0.125, 0.25, 0.0, 0.0, cell, center);
    vec3 hsv;
    vec3 tint = tuaRandomColor(cell, vec3(0.0, 0.55, 0.75), vec3(1.0), hsv);
    vec2 scaled = tuaComplexMultiply(tile - 0.5, vec2(4.0, 0.0));
    vec4 rotation = tuaQuaternionFromAngleAxis(15.0, vec3(0.0, 0.0, 1.0));
    vec3 turned = tuaQuaternionRotateVector(vec3(scaled, 0.0), rotation);
    // player.png has 128 px frames with a one-pixel gutter. Sample inside the frame.
    vec2 frame = cell + vec2(2.0, 1.0);
    vec2 pixel = clamp(turned.xy * 1.25 + 0.5, 0.0, 1.0) * 127.0 + 0.5;
    vec4 sprite = Texel(image, (frame * 129.0 + pixel) / 902.0);
    float coverage = step(max(abs(turned.x), abs(turned.y)), 0.4);
    return vec4(mix(tint * 0.5, sprite.rgb, sprite.a * coverage), 1.0) * color;
}
