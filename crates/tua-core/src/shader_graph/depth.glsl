vec4 tuaSpriteTextureSample(vec2 uv, float mask, Image sprite)
{
    vec4 rgba = Texel(sprite, clamp(uv, 0.0, 1.0));
    return vec4(rgba.rgb, rgba.a * clamp(mask, 0.0, 1.0));
}

vec2 tuaBillboardUV(vec2 uv, vec2 tilt, float perspective, vec2 scale, vec2 pivot, out float mask, out float depth)
{
    vec2 localUV = (uv - pivot) / max(abs(scale), vec2(0.0001));
    depth = clamp(0.5 + dot(tilt, localUV), 0.0, 1.0);
    vec2 projected = pivot + localUV / max(0.05, 1.0 + perspective * (depth - 0.5));
    mask = all(equal(projected, clamp(projected, 0.0, 1.0))) ? 1.0 : 0.0;
    return projected;
}

vec2 tuaParallaxUV(vec2 uv, float height, vec2 viewDir, float strength, float center, out vec2 offset)
{
    offset = (height - center) * strength * viewDir;
    return uv + offset;
}

vec4 tuaFakeDepthShade(vec4 color, float depth, float mask, vec2 lightDir, float ambient, float lightAmt, float rimAmt)
{
    float z = clamp(depth, 0.0, 1.0);
    vec3 normal = normalize(vec3(-4.0 * vec2(dFdx(z), dFdy(z)), 1.0));
    vec3 light = normalize(vec3(lightDir / max(length(lightDir), 0.0001), 1.0));
    float rim = 1.0 - normal.z;
    float shade = max(ambient, 0.0) + lightAmt * max(0.0, dot(light, normal)) + rimAmt * rim * rim;
    return vec4(clamp(color.rgb * shade, 0.0, 1.0), color.a * clamp(mask, 0.0, 1.0));
}

vec4 tuaBillboardShadow(vec2 uv, float mask, float depth, vec2 offset, float soft, float opacity, vec4 color, out float coverage)
{
    vec2 delta = abs(uv - (0.35 + clamp(depth, 0.0, 1.0)) * offset - 0.5);
    float distanceToEdge = max(delta.x, delta.y) - 0.5;
    float falloff = 1.0 - smoothstep(0.0, max(soft, 0.0001), distanceToEdge);
    coverage = falloff * clamp(mask, 0.0, 1.0) * clamp(opacity, 0.0, 1.0);
    return vec4(color.rgb, color.a * coverage);
}

vec2 tuaAtlasSliceUV(vec2 uv, float slice, float columns, float rows, out float mask, out float depth)
{
    vec2 grid = max(vec2(1.0), floor(vec2(columns, rows) + 0.5));
    float last = grid.x * grid.y - 1.0;
    float index = clamp(floor(slice + 0.5), 0.0, last);
    vec2 cell = vec2(mod(index, grid.x), floor(index / grid.x));
    vec2 bounded = clamp(uv, 0.0, 1.0);
    mask = all(equal(uv, bounded)) ? 1.0 : 0.0;
    depth = index / max(last, 1.0);
    return (cell + bounded) / grid;
}

vec4 tuaStackedSpriteSample(Image atlas, vec2 uv, float columns, float rows, float layers, vec2 viewDir, float depthAmt, float alphaCut, out float mask, out float depth)
{
    vec2 grid = max(vec2(1.0), floor(vec2(columns, rows) + 0.5));
    float count = clamp(floor(layers + 0.5), 1.0, min(16.0, grid.x * grid.y));
    vec4 accum = vec4(0.0);
    float farthest = 0.0;
    for (int i = 0; i < 16; i++) {
        float index = float(i);
        if (index < count) {
            float z = index / max(count - 1.0, 1.0);
            vec2 p = uv + viewDir * ((z - 0.5) * depthAmt);
            vec2 cell = vec2(mod(index, grid.x), floor(index / grid.x));
            vec2 bounded = clamp(p, 0.0, 1.0);
            vec4 layer = Texel(atlas, (cell + bounded) / grid);
            float alpha = all(equal(p, bounded)) ? layer.a : 0.0;
            accum += vec4(layer.rgb, 1.0) * (alpha * (1.0 - accum.a));
            farthest = max(farthest, z * alpha);
        }
    }
    depth = farthest;
    mask = step(alphaCut, accum.a);
    return vec4(accum.rgb / max(accum.a, 0.0001), accum.a);
}
