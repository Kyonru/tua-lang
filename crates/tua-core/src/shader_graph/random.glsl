float tuaRandomIntegerRange(vec2 seed, float minimum, float maximum)
{
    float r = fract(sin(dot(seed, vec2(127.1, 311.7))) * 43758.5453);
    float first = ceil(minimum);
    float count = max(1.0, ceil(maximum) - first);
    return first + floor(r * count);
}

vec2 tuaRandomCircle(vec2 seed, float mode)
{
    vec2 phase = seed.x * vec2(127.1, 269.5) + seed.y * vec2(311.7, 183.3);
    vec2 r = fract(sin(phase) * 43758.5453);
    float angle = 6.28318530718 * r.x;
    float radius = mode < 0.5 ? sqrt(r.y) : 1.0;
    return radius * vec2(cos(angle), sin(angle));
}

vec3 tuaRandomSphere(vec2 seed, float mode)
{
    vec3 phase = seed.x * vec3(127.1, 269.5, 419.2) + seed.y * vec3(311.7, 183.3, 371.9);
    vec3 r = fract(sin(phase) * 43758.5453);
    float angle = 6.28318530718 * r.x;
    float z = 2.0 * r.y - 1.0;
    float radius = mode < 0.5 ? pow(r.z, 1.0 / 3.0) : 1.0;
    vec2 xy = sqrt(max(0.0, 1.0 - z * z)) * vec2(cos(angle), sin(angle));
    return radius * vec3(xy, z);
}

vec4 tuaRandomRotation(vec2 seed)
{
    vec3 phase = seed.x * vec3(127.1, 269.5, 419.2) + seed.y * vec3(311.7, 183.3, 371.9);
    vec3 r = fract(sin(phase) * 43758.5453);
    vec2 angle = r.yz * 6.28318530718;
    vec2 xy = sqrt(1.0 - r.x) * vec2(sin(angle.x), cos(angle.x));
    vec2 zw = sqrt(r.x) * vec2(sin(angle.y), cos(angle.y));
    return normalize(vec4(xy, zw));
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
