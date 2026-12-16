-- CPU expectations are independent of generated source and catalog defaults.
-- Default error budget is two RGBA8 steps (tint and canvas quantization).
local ref = {}
local function mix(a, b, f)
    return a + (b - a) * f
end
local function flash(base, color, amount)
    for i = 1, 3 do
        base[i] = mix(base[i], color[i], math.min(1, math.max(0, amount)))
    end
    return base
end

ref["texture-pass"] = function(u, v, t, sample)
    return sample(u, v)
end
ref.wave = function(u, v, t, sample)
    local phase = 44.8 * t
    return sample(u + 0.025 * math.sin(28 * v + phase), v + 0.00875 * math.cos(28 * u + phase))
end
ref["hit-flash"] = function(u, v, t, sample)
    return flash(sample(u, v), {1, 1, 1}, 0.65)
end
ref.posterize = function(u, v, t, sample)
    local c = sample(u, v)
    for i = 1, 3 do
        c[i] = math.floor(4 * c[i]) / 4
    end
    return c
end
ref["opacity-fade"] = function(u, v, t, sample)
    local c = sample(u, v)
    c[4] = c[4] * 0.45
    return c
end

local sin, cos, floor, abs, sqrt = math.sin, math.cos, math.floor, math.abs, math.sqrt
local function clamp(x)
    return math.max(0, math.min(1, x))
end
local function frac(x)
    return x - floor(x)
end
local function smooth(x)
    x = clamp(x)
    return x * x * (3 - 2 * x)
end
local function length(x, y)
    return sqrt(x * x + y * y)
end
local function rotate(x, y, angle)
    return 0.5 + x * cos(angle) - y * sin(angle), 0.5 + y * cos(angle) + x * sin(angle)
end
local function over(a, b)
    local back = b[4] * (1 - a[4])
    local alpha = a[4] + back
    local c = {0, 0, 0, alpha}
    for i = 1, 3 do
        c[i] = (a[i] * a[4] + b[i] * back) / math.max(alpha, 0.0001)
    end
    return c
end

ref["fake-3d-billboard"] = function(u, v, time, sample, w, h)
    local x, y = (u - 0.5) / 0.92, (v - 0.5) / 0.92
    local z = 0.5 + x * 0.28 - y * 0.18
    local f = 1 + 0.45 * (z - 0.5)
    local a, b = 0.5 + x / f, 0.5 + y / f
    if a < 0 or a > 1 or b < 0 or b > 1 then return {0, 0, 0, 0} end
    local front = sample(a, b)
    local nx, ny = -4 * 0.28 / (w * 0.92), 4 * 0.18 / (h * 0.92)
    local nz = 1 / sqrt(1 + nx * nx + ny * ny)
    local light = (1 - (nx * 0.45 + ny * 0.7) / length(0.45, 0.7)) * nz / sqrt(2)
    local shade = 0.82 + 0.35 * light + 0.2 * (1 - nz)^2
    for i = 1, 3 do
        front[i] = clamp(front[i] * shade)
    end
    local r = math.max(abs(u - 0.5 - (0.35 + z) * 0.06), abs(v - 0.5 - (0.35 + z) * 0.08))
    return over(front, {0, 0, 0, 0.36 * (1 - smooth((r - 0.5) / 0.16))})
end
ref.outline = function(u, v, time, sample, w, h)
    local c = sample(u, v)
    local neighbor = 0
    for i = -1, 1 do
        for j = -1, 1 do
            local a, b = u + i * 3 / w, v + j * 3 / h
            if (i ~= 0 or j ~= 0) and a >= 0 and a <= 1 and b >= 0 and b <= 1 then
                neighbor = math.max(neighbor, sample(a, b)[4])
            end
        end
    end
    local alpha = c[4]
    c[4] = mix(alpha, 1, smooth((neighbor - 0.001) / 0.499))
    return flash(c, {1, 1, 1}, 1 - smooth((alpha - 0.18) / 0.74))
end
ref.dissolve = function(u, v, t, sample)
    -- The hash amplifies rounding across the threshold. Round at float
    -- precision before taking each fractional part, using dyadic UVs.
    local function f(x)
        return (love.data.unpack("f", love.data.pack("string", "f", x)))
    end
    local x, y = frac(f(f(97.31) * u)), frac(f(f(103.17) * v))
    local d = f(f(x * f(y + f(19.19))) + f(y * f(x + f(19.19))))
    local n = frac(f(f(x + d) * f(y + d)))
    local c = sample(u, v)
    c[4] = c[4] * smooth((n - 0.42) / 0.08)
    return flash(c, {1, 0.45, 0.05}, smooth((n - 0.42) / 0.035) - smooth((n - 0.455) / 0.055)), 0.035
end
ref["rim-glow"] = function(u, v, t, sample)
    return flash(sample(u, v), {0.25, 0.8, 1}, 1.2 * (2 * length(u - 0.5, v - 0.5))^2.8)
end
ref.pixelate = function(u, v, t, sample, w, h)
    return sample(floor(u * w / 10) * 10 / w, floor(v * h / 10) * 10 / h)
end
ref["chromatic-aberration"] = function(u, v, t, sample)
    local c = sample(u, v)
    local d = 0.006 / length(u - 0.5, v - 0.5)
    c[1] = sample(u + (u - 0.5) * d, v + (v - 0.5) * d)[1]
    c[3] = sample(u - (u - 0.5) * d, v - (v - 0.5) * d)[3]
    return c
end
ref["twirl-portal"] = function(u, v, t, sample)
    local x, y = u - 0.5, v - 0.5
    return sample(rotate(x, y, 3.5 * clamp(1 - 2 * length(x, y))))
end
ref["rotating-texture"] = function(u, v, t, sample)
    return sample(rotate(u - 0.5, v - 0.5, t))
end
ref["tiled-offset"] = function(u, v, t, sample)
    return sample(u * 2 + 0.1, v * 2)
end
ref["texture-strength"] = function(u, v, t, sample)
    local c = sample(u, v)
    return {c[1] * 1.45, c[2] * 1.45, c[3] * 1.45, c[4]^2.8}
end

return ref
