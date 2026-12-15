vec2 tuaReflectionSymmetry(vec2 uv, vec2 pivot, vec2 direction, float glide)
{
    vec2 along = length(direction) > 0.000001 ? normalize(direction) : vec2(0.0, 1.0);
    vec2 normal = vec2(along.y, -along.x);
    float side = dot(uv - pivot, normal);
    return side < 0.0 ? uv - 2.0 * side * normal - glide * along : uv;
}

vec2 tuaRotationSymmetry(vec2 uv, vec2 pivot, float angleRad, float order)
{
    vec2 delta = uv - pivot;
    if (all(equal(delta, vec2(0.0)))) return pivot;
    float sector = 6.28318530718 / max(1.0, floor(order + 0.5));
    float turns = (atan(delta.y, delta.x) - angleRad) / sector;
    float rotation = -sector * floor(turns + 0.000001);
    float c = cos(rotation);
    float s = sin(rotation);
    return pivot + mat2(c, s, -s, c) * delta;
}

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
