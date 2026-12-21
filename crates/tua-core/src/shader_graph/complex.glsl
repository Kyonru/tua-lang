vec2 tuaComplexConjugate(vec2 a)
{
    return vec2(a.x, -a.y);
}

vec2 tuaComplexReciprocal(vec2 a)
{
    return vec2(a.x, -a.y) / max(dot(a, a), 0.000001);
}

vec2 tuaComplexMultiply(vec2 a, vec2 b)
{
    return mat2(a.x, a.y, -a.y, a.x) * b;
}

vec2 tuaComplexDivide(vec2 a, vec2 b)
{
    return vec2(dot(a, b), dot(a, vec2(-b.y, b.x))) / max(dot(b, b), 0.000001);
}

vec2 tuaComplexExp(vec2 a)
{
    return exp(clamp(a.x, -80.0, 80.0)) * vec2(cos(a.y), sin(a.y));
}

vec2 tuaComplexLog(vec2 a)
{
    float phase = all(equal(a, vec2(0.0))) ? 0.0 : atan(a.y, a.x);
    return vec2(log(max(length(a), 0.001)), phase);
}

vec2 tuaComplexPower(vec2 a, vec2 b)
{
    if (all(equal(b, vec2(0.0)))) return vec2(1.0, 0.0);
    if (all(equal(a, vec2(0.0)))) return vec2(0.0);
    float logRadius = log(max(length(a), 0.001));
    float phase = atan(a.y, a.x);
    float angle = dot(b, vec2(phase, logRadius));
    float magnitude = exp(clamp(dot(b, vec2(logRadius, -phase)), -80.0, 80.0));
    return magnitude * vec2(cos(angle), sin(angle));
}
