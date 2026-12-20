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

ref["complex-power-warp"] = function(u, v, t, sample)
    local x, y = u - 0.5, v - 0.5
    local a, r = math.atan2(y, x), length(x, y)
    local radius = 0.9 * r^1.35 * math.exp(-0.22 * a)
    local angle = 1.35 * a + 0.22 * math.log(r)
    return sample(0.5 + radius * cos(angle), 0.5 + radius * sin(angle))
end
ref["quaternion-uv-rotate"] = function(u, v, t, sample)
    -- Two seconds at 45 degrees per second gives an exact quarter turn.
    if t == 0 then return sample(u, v) end
    assert(t == 2)
    return sample(1 - v, u)
end
ref["symmetry-kaleidoscope"] = function(u, v, t, sample)
    local x, y = u - 0.5, v - 0.5
    local angle = (math.atan2(y, x) - t) % (math.pi / 4) + t
    local r = length(x, y)
    local a, b = r * cos(angle), r * sin(angle)
    return sample(0.5 + abs(a), 0.5 + b - (a < 0 and 0.04 or 0))
end

-- A driver may round the sine hash differently. Independently partition
-- the image by nearest triangular-lattice center and check the exact zero
-- seed, the HSV range, distinct cells and repeatability across frames.
local cells = {["0,0"] = {0.351, 0.72852, 0.78, 1}}
ref["random-color-tiles"] = function(u, v, t, sample, w, h, noise, actual)
    local x, y = u / 0.16, v / 0.16
    local distance, key = math.huge
    local row = floor(y * 2 / sqrt(3))
    for j = row, row + 1 do
        local i = floor(x - j / 2 + 0.5)
        local d = length(x - i - j / 2, y - j * sqrt(3) / 2)
        if d < distance then
            key = i .. "," .. j
            distance = d
        end
    end
    if not cells[key] then
        local r, g, b = actual[1]/0.8, actual[2]/0.6, actual[3]/0.4
        local top, bottom = math.max(r, g, b), math.min(r, g, b)
        local sat = (top - bottom) / top
        local hue = (top == b and (4 + (r - g) / (top - bottom)) or (6 + (g - b) / (top - bottom))) / 6
        assert(top >= 0.77 and sat >= 0.53 and hue >= 0.51 and hue <= 0.96, "HSV outside requested range")
        for other, color in pairs(cells) do
            assert(r ~= color[1] or g ~= color[2] or b ~= color[3], "duplicate cells " .. other .. " and " .. key)
        end
        cells[key] = {r, g, b, 1}
    end
    return cells[key]
end
ref["checker-flash"] = function(u, v, t, sample, w, h)
    -- Integrate the parity over the pixel, including fractional boundaries.
    local function odd(a, b)
        local k = floor(a)
        local split = math.min(k + 1, b)
        return ((split - a) * (k % 2) + (b - split) * ((k + 1) % 2)) / (b - a)
    end
    local x, y = odd(10*u - 5/w, 10*u + 5/w), odd(10*v - 5/h, 10*v + 5/h)
    return flash(sample(u, v), {0.2, 0.9, 1}, x + y - 2*x*y)
end
ref["pattern-whirl"] = function(u, v, t, sample, w, h)
    local x, y = (u - 0.5) * 4, (v - 0.5) * 4
    local r, dr = footprint(function(a, b) return 4 * length(a - 0.5, b - 0.5) end, u, v, w, h)
    local angle = math.deg(math.atan2(y, x)) - 95 * r
    local span = math.deg((abs(y)*4/w + abs(x)*4/h) / r^2) + 95 * dr
    local lo, hi = angle - span/2, angle + span/2
    local coverage = 0
    for k = floor(lo / 42) - 1, floor(hi / 42) + 1 do
        coverage = coverage + math.max(0, math.min(hi, 42*k + 12) - math.max(lo, 42*k - 12))
    end
    return flash(sample(u, v), {1, 0.25, 0.7}, coverage / span)
end
local function hash(x, y)
    local function permute(n) return ((34*n + 1)*n) % 289 end
    return permute((permute(floor(4093*x) % 289) + floor(4093*y)) % 289) / 289
end
ref["voronoi-energy"] = function(u, v, t, sample)
    local x, y, best = u * 16, v * 16, 1
    for i = floor(x) - 1, floor(x) + 1 do
        for j = floor(y) - 1, floor(y) + 1 do
            local d = length(x - i - hash(i, j), y - j - hash(i + 5.25, j + 1.25))
            best = math.min(best, d)
        end
    end
    return flash(sample(u, v), {0.1, 0.75, 1}, 1 - best)
end
ref["truchet-tiles"] = function(u, v, t, sample, w, h)
    local x, y = (u + t*0.04) / 0.16, (v + t*0.02) / 0.16
    local transform = floor(hash(floor(x) + 7, floor(y) + 7) * 8)
    x, y = frac(x), frac(y)
    if (transform >= 4) ~= (transform % 2 == 1) then x = 1 - x end
    local gap = math.min(abs(length(x, y) - 0.5), abs(length(1-x, 1-y) - 0.5))
    local mask = smooth(0.5 + (0.08 - gap) * 0.16 * math.min(w, h))
    return flash(sample(u, v), {0.15, 0.9, 1}, mask)
end

local function water(masked)
    return function(u, v, t, sample)
        local scale, amount = masked and 12 or 10, masked and 0.02 or 0.025
        local x, y = scale * u + 0.18 * t, scale * v + 0.1314 * t
        local function lattice(i, j, channel)
            local seed = (i * 37 + j * 71) % 251
            if channel == 1 then return (seed * (seed + 13) % 251) / 251 end
            return ((seed * (3 * seed + 23) + 81) % 251) / 251
        end
        local function noise(channel)
            local function row(j)
                return mix(lattice(floor(x), j, channel), lattice(floor(x)+1, j, channel), smooth(frac(x)))
            end
            return (2 * mix(row(floor(y)), row(floor(y)+1), smooth(frac(y))) - 1) * amount
        end
        local base, moved = sample(u, v), sample(u + noise(1), v + noise(2))
        if masked and (base[4] < 0.5 or moved[4] < 0.5) then return base end
        return moved
    end
end
ref["water-shimmer"] = water(false)
ref["masked-water-shimmer"] = water(true)
ref["texture-noise-water"] = function(u, v, time, sample, w, h, noiseAt)
    local function repeatUV(coord) return frac((coord + time / 20) * 65 / 64) end
    local n = noiseAt(repeatUV(u), repeatUV(v))
    return sample(u + 0.1 * (n[1] - 0.7071*n[3] - 0.5), v + 0.1 * (n[2] - 0.7071*n[3] - 0.5))
end

-- Gaussian weights over points `reach` pixels apart, with color weighted by
-- alpha so clear pixels do not darken the edges.
local function blurred(sample, points)
    local sum, total = {0, 0, 0, 0}, 0
    for _, point in ipairs(points) do
        local c = sample(point[1], point[2])
        for i = 1, 3 do
            sum[i] = sum[i] + c[i] * c[4] * point[3]
        end
        sum[4] = sum[4] + c[4] * point[3]
        total = total + point[3]
    end
    for i = 1, 3 do
        sum[i] = sum[i] / math.max(sum[4], 0.0001)
    end
    sum[4] = sum[4] / total
    return sum
end
ref.blur = function(u, v, t, sample, w, h)
    local points = {}
    for x = -2, 2 do
        for y = -2, 2 do
            points[#points + 1] = {u + 2 * x / w, v + 2 * y / h, math.exp(-(x * x + y * y) / 2)}
        end
    end
    return blurred(sample, points)
end
ref["directional-blur"] = function(u, v, t, sample, w)
    local points = {}
    for i = -4, 4 do
        points[#points + 1] = {u + 2 * i / w, v, math.exp(-i * i / 8)}
    end
    return blurred(sample, points)
end
-- Bloom draws twice: across keeps the bright parts, down sets the strength.
ref.bloom = function(u, v, t, sample, w, h, mapAt, actual, direction)
    local across = direction[1] == 1
    local sum, total = {0, 0, 0}, 0
    for i = -6, 6 do
        local c = sample(u + direction[1] * i * 4 / 3 / w, v + direction[2] * i * 4 / 3 / h)
        local r, g, b = c[1] * c[4], c[2] * c[4], c[3] * c[4]
        local top = math.max(r, g, b)
        local weight = math.exp(-i * i / 18)
        local kept = weight * (across and (top > 0.6 and 1 - 0.6 / top or 0) or 2)
        sum = {sum[1] + r * kept, sum[2] + g * kept, sum[3] + b * kept}
        total = total + weight
    end
    return {sum[1] / total, sum[2] / total, sum[3] / total, 1}
end
ref["card-foil"] = function(u, v, t, sample)
    local c = sample(u, v)
    local along = (u + v) / 2 - 0.5
    local band = 1 - smooth(abs(along) / 0.2)
    for i, phase in ipairs({0, 0.333, 0.667}) do
        local spectrum = 0.5 + 0.5 * cos(2 * math.pi * (along / 0.2 * 0.5 + phase))
        c[i] = math.min(1, c[i] + spectrum * band * 0.7)
    end
    return c
end
-- No CPU can repeat a GPU's grain exactly, so check its range here and its
-- average in ref.grainChecks.
local grain = {}
ref["film-grain"] = function(u, v, t, sample, w, h, mapAt, actual)
    local c = sample(u, v)
    for i = 1, 3 do
        if c[i] > 0.06 and c[i] < 0.94 then
            local moved = actual[i] / ({0.8, 0.6, 0.4})[i] - c[i]
            grain.count = (grain.count or 0) + 1
            grain.sum = (grain.sum or 0) + moved
            grain.spread = (grain.spread or 0) + abs(moved)
        end
    end
    return c, 0.05 + 0.009
end
ref.grainChecks = function()
    local mean, spread = grain.sum / grain.count, grain.spread / grain.count
    assert(abs(mean) < 0.006, "grain is not centered: " .. mean)
    -- Uniform grain from -0.05 to 0.05 moves a color by 0.025 on average.
    assert(spread > 0.018 and spread < 0.032, "grain spread " .. spread)
    grain = {}
end
ref["tilt-shift"] = function(u, v, t, sample, w, h)
    local reach = 3 * smooth((abs(v - 0.5) - 0.15) / 0.25)
    local points = {}
    for x = -2, 2 do
        for y = -2, 2 do
            points[#points + 1] = {u + reach * x / w, v + reach * y / h, math.exp(-(x * x + y * y) / 2)}
        end
    end
    return blurred(sample, points)
end
ref.sharpen = function(u, v, t, sample, w, h)
    local c = sample(u, v)
    local around = {0, 0, 0}
    for _, d in ipairs({{1 / w, 0}, {-1 / w, 0}, {0, 1 / h}, {0, -1 / h}}) do
        local n = sample(u + d[1], v + d[2])
        for i = 1, 3 do
            around[i] = around[i] + n[i] * n[4] / 4
        end
    end
    for i = 1, 3 do
        local own = c[i] * c[4]
        c[i] = clamp((own + (own - around[i]) * 0.8) / math.max(c[4], 0.0001))
    end
    return c
end
-- Red-blind, green-blind and blue-blind. The preset shows green-blind.
local blindness = {
    [0] = {{0.152286, 1.052583, -0.204868}, {0.114503, 0.786281, 0.099216}, {-0.003882, -0.048116, 1.051998}},
    {{0.367322, 0.860646, -0.227968}, {0.280085, 0.672501, 0.047413}, {-0.011820, 0.042940, 0.968881}},
    {{1.255528, -0.076749, -0.178779}, {-0.078411, 0.930809, 0.147602}, {0.004733, 0.691367, 0.303900}},
}
ref.colorBlindKind = 1
ref["color-blind-view"] = function(u, v, t, sample)
    local c = sample(u, v)
    local r, g, b = c[1] ^ 2.2, c[2] ^ 2.2, c[3] ^ 2.2
    for i, row in ipairs(blindness[ref.colorBlindKind]) do
        c[i] = clamp(row[1] * r + row[2] * g + row[3] * b) ^ (1 / 2.2)
    end
    return c
end
ref["crt-screen"] = function(u, v, t, sample, w, h)
    local x, y = 2 * u - 1, 2 * v - 1
    local a, b = x * (1 + 0.12 * y * y), y * (1 + 0.12 * x * x)
    local c = sample((a + 1) / 2, (b + 1) / 2)
    local visible = 1 - smooth((80 / h - 0.35) / 0.15)
    local beam = 1 - 0.35 * visible * cos(math.pi * 80 * (b + 1) / 2)^2
    for i = 1, 3 do
        c[i] = c[i] * beam
    end
    c[4] = c[4] * smooth((1 - abs(a)) / 0.03) * smooth((1 - abs(b)) / 0.03)
    return c
end
ref["normal-map-light"] = function(u, v, t, sample, w, h, mapAt)
    local function unit(x, y, z)
        local n = sqrt(x * x + y * y + z * z)
        return x / n, y / n, z / n
    end
    local m = mapAt(u, v)
    local nx, ny, nz = unit(2 * m[1] - 1, 1 - 2 * m[2], math.max(2 * m[3] - 1, 0) + 0.0001)
    local lx, ly, lz = unit(0.3 - u, 0.25 - v, 0.3)
    local hx, hy, hz = unit(lx, ly, lz + 1)
    local fade = 1 - smooth(length(0.3 - u, 0.25 - v) / 0.9)
    local diffuse = math.max(nx * lx + ny * ly + nz * lz, 0)
    local glint = 0.5 * math.max(nx * hx + ny * hy + nz * hz, 0)^24
    local c = sample(u, v)
    for i, light in ipairs({1, 0.9, 0.7}) do
        c[i] = c[i] * (0.3 + light * fade * diffuse) + light * fade * glint
    end
    return c
end
ref["image-distort"] = function(u, v, t, sample, w, h, mapAt)
    local m = mapAt(u, v)
    return sample(u + 0.06 * (2 * m[1] - 1), v + 0.06 * (2 * m[2] - 1))
end
local function brightness(c)
    return 0.299 * c[1] + 0.587 * c[2] + 0.114 * c[3]
end
ref["image-palette"] = function(u, v, t, sample, w, h, mapAt)
    local c = sample(u, v)
    local color = mapAt(0.002 + 0.996 * brightness(c), 0.5)
    return {color[1], color[2], color[3], c[4]}
end
ref["four-colors"] = function(u, v, t, sample)
    local c = sample(u, v)
    local colors = {{0.06, 0.22, 0.06}, {0.19, 0.38, 0.19}, {0.55, 0.67, 0.06}, {0.78, 0.86, 0.35}}
    local color = colors[math.min(3, floor(4 * brightness(c))) + 1]
    return {color[1], color[2], color[3], c[4]}
end
ref["light-rays"] = function(u, v, t, sample)
    local rays = {0, 0, 0}
    for i = 1, 24 do
        local part = 0.7 * i / 24
        local c = sample(u + (0.5 - u) * part, v + (0.1 - v) * part)
        local amount = smooth((brightness(c) * c[4] - 0.4) / 0.6) * 0.94^(i - 1) * 1.5 / 24
        for k = 1, 3 do
            rays[k] = rays[k] + c[k] * amount
        end
    end
    local base = sample(u, v)
    local alpha = math.max(base[4], math.min(math.max(rays[1], rays[2], rays[3]), 1))
    local c = {0, 0, 0, alpha}
    for i = 1, 3 do
        c[i] = (base[i] * base[4] + rays[i]) / math.max(alpha, 0.0001)
    end
    return c
end

return ref
