tern.markdown.fence("examples.readings/v2", function(source)
    local a, b, c = source:match("^(%d+) (%d+) (%d+)$")
    if not a or tonumber(a) > 100 or tonumber(b) > 100 or tonumber(c) > 100 then return nil end
    local function bar(value, y)
        return `<rect y="{y}" width="{tonumber(value) * 2}" height="16" rx="2" fill="currentColor"/>`
    end
    return `<svg viewBox="0 0 240 96" aria-label="Three sensor readings: {a}, {b}, {c}">`
        .. bar(a, 12) .. bar(b, 40) .. bar(c, 68) .. "</svg>"
end)
