vec4 tuaQuaternionInverse(vec4 q)
{
    float norm2 = dot(q, q);
    return norm2 > 0.000000000001 ? vec4(-q.xyz, q.w) / norm2 : vec4(0.0, 0.0, 0.0, 1.0);
}

vec4 tuaQuaternionFromEuler(vec3 eulerDeg)
{
    vec3 halfAngles = radians(eulerDeg) * 0.5;
    vec3 s = sin(halfAngles);
    vec3 c = cos(halfAngles);
    vec4 yx = vec4(c.y * s.x, s.y * c.x, -s.y * s.x, c.x * c.y);
    return normalize(c.z * yx + s.z * vec4(yx.y, -yx.x, yx.w, -yx.z));
}

vec4 tuaQuaternionFromAngleAxis(float angleDeg, vec3 axis)
{
    vec3 direction = length(axis) > 0.000001 ? normalize(axis) : vec3(0.0, 0.0, 1.0);
    float angle = radians(angleDeg) * 0.5;
    return vec4(direction * sin(angle), cos(angle));
}

float tuaQuaternionToAngleAxis(vec4 q, out vec3 axis)
{
    vec4 unitQ = length(q) > 0.000001 ? normalize(q) : vec4(0.0, 0.0, 0.0, 1.0);
    float sine = length(unitQ.xyz);
    axis = sine > 0.000001 ? unitQ.xyz / sine : vec3(1.0, 0.0, 0.0);
    return degrees(2.0 * atan(sine, unitQ.w));
}

vec4 tuaQuaternionFromToRotation(vec3 fromDir, vec3 toDir)
{
    vec3 x = vec3(1.0, 0.0, 0.0);
    vec3 a = length(fromDir) > 0.000001 ? normalize(fromDir) : x;
    vec3 b = length(toDir) > 0.000001 ? normalize(toDir) : x;
    vec3 axis = cross(a, b);
    float cosine = dot(a, b);
    float sine = length(axis);
    if (sine <= 0.000001) {
        if (cosine >= 0.0) return vec4(0.0, 0.0, 0.0, 1.0);
        vec3 basis = abs(a.x) < 0.8 ? x : vec3(0.0, 1.0, 0.0);
        return vec4(normalize(cross(a, basis)), 0.0);
    }
    float angle = 0.5 * atan(sine, cosine);
    return vec4(axis * (sin(angle) / sine), cos(angle));
}

vec4 tuaQuaternionMultiply(vec4 p, vec4 q)
{
    vec4 identityQ = vec4(0.0, 0.0, 0.0, 1.0);
    vec4 a = length(p) > 0.000001 ? normalize(p) : identityQ;
    vec4 b = length(q) > 0.000001 ? normalize(q) : identityQ;
    vec3 v = cross(a.xyz, b.xyz) + a.w * b.xyz + b.w * a.xyz;
    return normalize(vec4(v, a.w * b.w - dot(a.xyz, b.xyz)));
}

vec3 tuaQuaternionRotateVector(vec3 v, vec4 q)
{
    vec4 rotation = length(q) > 0.000001 ? normalize(q) : vec4(0.0, 0.0, 0.0, 1.0);
    vec3 delta = 2.0 * cross(rotation.xyz, v);
    return v + rotation.w * delta + cross(rotation.xyz, delta);
}

vec4 tuaQuaternionSlerp(vec4 p, vec4 q, float t)
{
    vec4 identityQ = vec4(0.0, 0.0, 0.0, 1.0);
    vec4 a = length(p) > 0.000001 ? normalize(p) : identityQ;
    vec4 b = length(q) > 0.000001 ? normalize(q) : identityQ;
    if (dot(a, b) < 0.0) b = -b;
    float u = clamp(t, 0.0, 1.0);
    float cosine = clamp(dot(a, b), 0.0, 1.0);
    if (cosine > 0.9995) return normalize(mix(a, b, u));
    float theta = acos(cosine);
    return normalize(sin(theta * (1.0 - u)) * a + sin(theta * u) * b);
}
