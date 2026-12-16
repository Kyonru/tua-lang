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

return ref
