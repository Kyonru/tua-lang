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

-- Adjacent fragments in a 2x2 quad share the same finite differences.
local function footprint(field, u, v, w, h)
    local dx = (floor(u * w) % 2 == 0 and 1 or -1) / w
    local dy = (floor(v * h) % 2 == 0 and 1 or -1) / h
    local d = field(u, v)
    return d, math.max(1e-7, abs(d - field(u + dx, v)) + abs(d - field(u, v + dy)))
end
local function fill(field, u, v, w, h)
    local d, width = footprint(field, u, v, w, h)
    return clamp(0.5 - d / width)
end
local function box(x, y, halfWidth, halfHeight, corner)
    local a, b = abs(x) - halfWidth, abs(y) - halfHeight
    if a < 0 and b < 0 then return math.max(a, b) - corner end
    return length(math.max(0, a), math.max(0, b)) - corner
end
ref["alpha-composite"] = function(u, v, t, sample, w, h)
    local function disk(x, y) return length(x - 0.43, y - 0.5) - 0.32 end
    local function rect(x, y) return box(x - 0.58, y - 0.5, 0.26, 0.26, 0.03) end
    local a = fill(disk, u, v, w, h)
    local b = fill(rect, u, v, w, h)
    return over({0.28, 0.6, 0.94, 0.62 * a}, {0.85, 0.12, 0.39, 0.62 * b})
end
ref["lab-complementary"] = function(u, v, t, sample)
    -- Reflect X and Z about Y in D65 Lab's cube-root space.
    local function curve(x)
        return x > (6/29)^3 and x^(1/3) or x * (29/6)^2 / 3 + 4/29
    end
    local function inverse(x)
        return x > 6/29 and x^3 or (x - 4/29) * 3 * (6/29)^2
    end
    local c = sample(u, v)
    local r, g, b = unpack(c)
    local x = (0.4124564*r + 0.3575761*g + 0.1804375*b) / 0.95047
    local y = 0.2126729*r + 0.7151522*g + 0.072175*b
    local z = (0.0193339*r + 0.119192*g + 0.9503041*b) / 1.08883
    x = 0.95047 * inverse(2 * curve(y) - curve(x))
    z = 1.08883 * inverse(2 * curve(y) - curve(z))
    return flash(c, {
        clamp(3.2404542*x - 1.5371385*y - 0.4985314*z),
        clamp(-0.969266*x + 1.8760108*y + 0.041556*z),
        clamp(0.0556434*x - 0.2040259*y + 1.0572252*z)
    }, 0.45)
end
ref["pixel-perfect-circle"] = function(u, v, t, sample, w, h)
    local x, y = u - 0.5, v - 0.5
    local dx, dy = 0.5 / w, 0.5 / h
    local vertical = (length(x - dx, y) < 0.34) ~= (length(x + dx, y) < 0.34)
    local horizontal = (length(x, y - dy) < 0.34) ~= (length(x, y + dy) < 0.34)
    return flash(sample(u, v), {0.1, 0.95, 1}, (vertical or horizontal) and 1 or 0)
end
ref["halftone-dots"] = function(u, v, t, sample, w, h)
    local c = sample(u, v)
    local offsets = {{0.012, 0}, {0.0095, 0.0065}, {0.006, 0.0105}}
    for i = 1, 3 do
        local level = clamp(floor(4 * ((c[i] - 0.5) * 1.45 + 0.5)) / 4)
        local a, b = unpack(offsets[i])
        local period = length(a, b)
        local x, y = rotate(u, v, -math.atan2(b, a))
        local r = length(frac((x - 0.5) / period + 0.5) - 0.5, frac((y - 0.5) / period + 0.5) - 0.5)
        local width = math.max(a/w + b/h, b/w + a/h) / period^2
        local dot = smooth(0.5 + (r - sqrt((1 - level) / 3.12)) / width)
        c[i] = (level == 0 or level == 1) and level or mix(dot, level, smooth(2 * width - 1))
    end
    flash(c, {1, 0.88, 0.62}, 0.16)
    local shade = 1 - 0.28 * smooth((length(u - 0.5, v - 0.5) - 0.42) / 0.287)
    return {c[1] * shade, c[2] * shade, c[3] * shade, c[4]}
end

local function clipped(field)
    return function(u, v, t, sample, w, h)
        local c = sample(u, v)
        c[4] = c[4] * fill(field, u, v, w, h)
        return c
    end
end
ref["sdf-circle-mask"] = clipped(function(x, y) return length(x - 0.5, y - 0.5) - 0.42 end)
ref["sdf-rounded-rectangle"] = clipped(function(x, y) return box(x - 0.5, y - 0.5, 0.29, 0.18, 0.06) end)
ref["sdf-ring-glow"] = function(u, v, t, sample, w, h)
    local function circle(x, y) return length(x - 0.5, y - 0.5) end
    local d, width = footprint(circle, u, v, w, h)
    local covered = math.max(0, math.min(0.42, d + width/2) - math.max(0.34, d - width/2))
    return flash(sample(u, v), {0.2, 0.9, 1}, covered / width)
end
ref["sdf-hex-badge"] = clipped(function(u, v)
    -- Fold one quadrant onto the nearest edge segment of a regular hexagon.
    local x, y = abs(u - 0.5), abs(v - 0.5)
    local s = sqrt(3)
    if y > x / s then x, y = x/2 + y*s/2, abs(x*s/2 - y/2) end
    if y > 0.28 / s then return length(x - 0.28, y - 0.28 / s) end
    return x - 0.28
end)
ref["sdf-crescent"] = function(u, v, t, sample, w, h)
    local function cut(x, y)
        return math.max(length(x - 0.45, y - 0.5) - 0.38, 0.3 - length(x - 0.6, y - 0.5))
    end
    return {0.9, 0.8, 0.2, fill(cut, u, v, w, h)}
end

return ref
