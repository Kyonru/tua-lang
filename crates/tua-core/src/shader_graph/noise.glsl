float tuaSimpleNoise(vec2 uv)
{
    vec2 cell = mod(floor(uv * 4093.0), 289.0);
    float key = mod((34.0 * cell.x + 1.0) * cell.x + cell.y, 289.0);
    return mod((34.0 * key + 1.0) * key, 289.0) / 289.0;
}

float tuaGradientNoise(vec2 uv, float scale)
{
    vec2 p = uv * max(scale, 0.0001);
    vec2 cell = floor(p);
    vec2 weight = smoothstep(vec2(0.0), vec2(1.0), fract(p));
    float lower = mix(tuaSimpleNoise(cell), tuaSimpleNoise(cell + vec2(1.0, 0.0)), weight.x);
    float upper = mix(tuaSimpleNoise(cell + vec2(0.0, 1.0)), tuaSimpleNoise(cell + 1.0), weight.x);
    return mix(lower, upper, weight.y);
}

float tuaFBMNoise(vec2 uv, float scale)
{
    float frequency = max(scale, 0.0001);
    float result = 0.0;
    float weight = 8.0;
    for (int octave = 0; octave < 4; octave++) {
        result += weight * tuaGradientNoise(uv, frequency);
        weight *= 0.5;
        frequency *= 2.0;
    }
    return result / 15.0;
}

vec2 tuaTruchetTiles(vec2 position, float size, float variants, float seed, float tileMode, float rotate, float reflectTile, float width, float time, vec2 scroll, out float index, out float mask)
{
    vec2 grid = (position + time * scroll) / max(size, 0.0001);
    vec2 cell = floor(grid);
    vec2 local = fract(grid) - 0.5;
    float turns = 4.0;
    float orientation = 0.0;
    if (tileMode >= 0.5) {
        bool hexagon = tileMode >= 1.5;
        if (hexagon) grid *= 2.0;
        vec2 basis = vec2(0.5, 0.866025404);
        vec2 axes = vec2(grid.x - grid.y * 0.577350269, grid.y * 1.154700538);
        cell = floor(axes);
        float upper = step(1.0, dot(fract(axes), vec2(1.0)));
        if (hexagon) {
            float corner = mod(cell.x - cell.y, 3.0);
            cell += corner < 0.5 ? vec2(upper) : (corner < 1.5 ? vec2(0.0, 1.0) : vec2(1.0, 0.0));
            local = 0.5 * (grid - vec2(cell.x, 0.0) - cell.y * basis);
            turns = 6.0;
        } else {
            vec2 center = cell + (1.0 + upper) / 3.0;
            local = (grid - vec2(center.x, 0.0) - center.y * basis) * 0.866025404;
            cell.x = 2.0 * cell.x + upper;
            turns = 3.0;
            orientation = upper * 1.047197551;
        }
    }
    float count = clamp(floor(variants), 1.0, 16.0);
    float rotations = rotate >= 0.5 ? turns : 1.0;
    float flips = reflectTile >= 0.5 ? 2.0 : 1.0;
    float choice = floor(tuaSimpleNoise(cell + seed) * count * rotations * flips);
    index = mod(choice, count);
    float transform = floor(choice / count);
    if (transform >= rotations) local.x = -local.x;
    float angle = orientation + mod(transform, rotations) * 6.28318530718 / turns;
    float c = cos(angle);
    float s = sin(angle);
    vec2 tile = mat2(c, s, -s, c) * local + 0.5;
    vec2 arcs = abs(vec2(length(tile), length(tile - 1.0)) - 0.5);
    float edge = min(arcs.x, arcs.y) - max(width, 0.0);
    float aa = max(0.0001, 0.5 * max(length(dFdx(grid)), length(dFdy(grid))));
    mask = width <= 0.0 ? 0.0 : 1.0 - smoothstep(-aa, aa, edge);
    return tile;
}

vec2 tuaRipple(vec2 uv, float time, float freq, float amp)
{
    return uv + vec2(amp * sin(freq * uv.y + time), 0.0);
}

float tuaVoronoiCells(vec2 uv, float scale)
{
    vec2 grid = uv * max(scale, 0.0001);
    vec2 cell = floor(grid);
    float closest = 1.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 neighbor = cell + vec2(float(x), float(y));
            vec2 site = neighbor + vec2(tuaSimpleNoise(neighbor), tuaSimpleNoise(neighbor + vec2(5.25, 1.25)));
            closest = min(closest, distance(grid, site));
        }
    }
    return closest;
}

float tuaCheckerboard(vec2 uv, float scale)
{
    vec2 grid = uv * max(scale, 1.0);
    vec2 pixel = max(fwidth(grid), vec2(0.0001));
    vec2 lo = abs(mod(grid - 0.5 * pixel, 2.0) - 1.0);
    vec2 hi = abs(mod(grid + 0.5 * pixel, 2.0) - 1.0);
    vec2 signAverage = clamp((lo - hi) / pixel, -1.0, 1.0);
    return 0.5 - 0.5 * signAverage.x * signAverage.y;
}
