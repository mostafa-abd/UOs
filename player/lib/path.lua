--- Turns the paths of SVG symbols into drawings of ASS, the language that mpv draws its texts with.
local path = {}
local unpack_all = table.unpack or unpack

--- An elliptical arc as cubic curves. Follows the implementation notes of SVG 1.1, F.6.5.
local function arc(x1, y1, rx, ry, turn, large, sweep, x2, y2, add)
  rx, ry = math.abs(rx), math.abs(ry)
  if rx == 0 or ry == 0 or (x1 == x2 and y1 == y2) then return add('l', x2, y2) end
  local cos, sin = math.cos(math.rad(turn)), math.sin(math.rad(turn))
  local dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
  local x, y = cos * dx + sin * dy, cos * dy - sin * dx
  local over = (x / rx) ^ 2 + (y / ry) ^ 2
  if over > 1 then rx, ry = rx * math.sqrt(over), ry * math.sqrt(over) end
  local square = (rx * ry) ^ 2 - (rx * y) ^ 2 - (ry * x) ^ 2
  local factor = math.sqrt(math.max(0, square / ((rx * y) ^ 2 + (ry * x) ^ 2)))
  if large == sweep then factor = -factor end
  local cx, cy = factor * rx * y / ry, -factor * ry * x / rx
  local mx, my = cos * cx - sin * cy + (x1 + x2) / 2, sin * cx + cos * cy + (y1 + y2) / 2
  local atan2 = math.atan2 or math.atan
  local from = atan2((y - cy) / ry, (x - cx) / rx)
  local delta = atan2((-y - cy) / ry, (-x - cx) / rx) - from
  if sweep == 1 and delta < 0 then delta = delta + 2 * math.pi end
  if sweep == 0 and delta > 0 then delta = delta - 2 * math.pi end
  local parts = math.ceil(math.abs(delta) / (math.pi / 2) - 1e-9)
  local step = delta / parts
  local handle = 4 / 3 * math.tan(step / 4)
  local point = function(px, py) return cos * rx * px - sin * ry * py + mx, sin * rx * px + cos * ry * py + my end
  for part = 1, parts do
    local a, b = from + (part - 1) * step, from + part * step
    local ax, ay = point(math.cos(a) - handle * math.sin(a), math.sin(a) + handle * math.cos(a))
    local bx, by = point(math.cos(b) + handle * math.sin(b), math.sin(b) - handle * math.cos(b))
    local ex, ey = point(math.cos(b), math.sin(b))
    add('b', ax, ay, bx, by, ex, ey)
  end
end

local sizes = { M = 2, L = 2, H = 1, V = 1, C = 6, S = 4, Q = 4, A = 7, Z = 0 }

--- Reads "M4 5h16v14H4z" as a list of lines: { x, y, closed, { 'l' or 'b', numbers… }, … }.
function path.parse(text)
  local shapes, shape = {}, nil
  local x, y, hx, hy = 0, 0, nil, nil
  local function add(kind, ...)
    if not shape then
      shape = { x = x, y = y }
      shapes[#shapes + 1] = shape
    end
    local numbers = { ... }
    shape[#shape + 1] = { kind, unpack_all(numbers) }
    x, y = numbers[#numbers - 1], numbers[#numbers]
  end
  for letter, rest in text:gmatch('(%a)([^%a]*)') do
    local big, numbers = letter:upper(), {}
    -- The flags of an arc may stand without a space between them, so they are read one by one.
    local at = 1
    while true do
      local is_flag = big == 'A' and (#numbers % 7 == 3 or #numbers % 7 == 4)
      local from, to = rest:find(is_flag and '[01]' or '[-+]?%d*%.?%d+', at)
      if not from then break end
      numbers[#numbers + 1] = tonumber(rest:sub(from, to))
      at = to + 1
    end
    local size, relative = sizes[big], letter ~= big
    if big == 'Z' then
      if shape then
        shape.closed = true
        x, y = shape.x, shape.y
      end
      shape = nil
    else
      for start = 1, #numbers, size do
        local n = { unpack_all(numbers, start, start + size - 1) }
        local ox, oy = relative and x or 0, relative and y or 0
        if big == 'M' and start == 1 then
          x, y, shape = n[1] + ox, n[2] + oy, nil
        elseif big == 'M' or big == 'L' then
          add('l', n[1] + ox, n[2] + oy)
        elseif big == 'H' then
          add('l', n[1] + ox, y)
        elseif big == 'V' then
          add('l', x, n[1] + oy)
        elseif big == 'C' then
          add('b', n[1] + ox, n[2] + oy, n[3] + ox, n[4] + oy, n[5] + ox, n[6] + oy)
          hx, hy = n[3] + ox, n[4] + oy
        elseif big == 'S' then
          add('b', hx and 2 * x - hx or x, hy and 2 * y - hy or y, n[1] + ox, n[2] + oy, n[3] + ox, n[4] + oy)
          hx, hy = n[1] + ox, n[2] + oy
        elseif big == 'Q' then
          local qx, qy, ex, ey = n[1] + ox, n[2] + oy, n[3] + ox, n[4] + oy
          add('b', x + (qx - x) * 2 / 3, y + (qy - y) * 2 / 3, ex + (qx - ex) * 2 / 3, ey + (qy - ey) * 2 / 3, ex, ey)
        elseif big == 'A' then
          arc(x, y, n[1], n[2], n[3], n[4], n[5], n[6] + ox, n[7] + oy, add)
        end
      end
    end
    if big ~= 'C' and big ~= 'S' then hx, hy = nil, nil end
  end
  return shapes
end

--- Whole numbers, eight to a pixel. The drawings are written after "\p4".
local function number(value) return string.format('%d', math.floor(value * 8 + 0.5)) end

local function points(out, numbers, scale, first, last, step)
  for at = first, last, step do
    out[#out + 1] = number(numbers[at] * scale)
    out[#out + 1] = number(numbers[at + 1] * scale)
  end
end

--- A drawing to fill.
function path.fill(shapes, scale)
  local out = {}
  for _, shape in ipairs(shapes) do
    out[#out + 1] = 'm'
    points(out, { shape.x, shape.y }, scale, 1, 1, 2)
    for _, part in ipairs(shape) do
      out[#out + 1] = part[1]
      points(out, part, scale, 2, #part, 2)
    end
  end
  return table.concat(out, ' ')
end

--- A drawing whose border is the line. ASS has no lines, so each one goes there and back again.
function path.line(shapes, scale)
  local out = {}
  for _, shape in ipairs(shapes) do
    out[#out + 1] = 'm'
    points(out, { shape.x, shape.y }, scale, 1, 1, 2)
    local corners = { { shape.x, shape.y } }
    local parts = { unpack_all(shape) }
    if shape.closed then parts[#parts + 1] = { 'l', shape.x, shape.y } end
    for _, part in ipairs(parts) do
      local ex, ey = part[#part - 1], part[#part]
      local from = corners[#corners]
      -- A line without a length has no border, and is meant as a dot.
      if part[1] == 'l' and math.abs(ex - from[1]) + math.abs(ey - from[2]) < 0.2 then ex = from[1] + 0.2 end
      corners[#corners + 1] = { ex, ey }
      out[#out + 1] = part[1]
      if part[1] == 'b' then points(out, part, scale, 2, 5, 2) end
      points(out, { ex, ey }, scale, 1, 1, 2)
    end
    for at = #parts, 1, -1 do
      local part = parts[at]
      out[#out + 1] = part[1]
      if part[1] == 'b' then points(out, { part[4], part[5], part[2], part[3] }, scale, 1, 3, 2) end
      points(out, corners[at], scale, 1, 1, 2)
    end
  end
  return table.concat(out, ' ')
end

--- A box with round corners.
function path.box(w, h, r)
  r = math.min(r or 0, w / 2, h / 2)
  if r <= 0 then
    return ('m 0 0 l %s 0 l %s %s l 0 %s'):format(number(w), number(w), number(h), number(h))
  end
  local k = r * 0.4477
  local n = number
  return ('m %s 0 l %s 0 b %s 0 %s %s %s %s l %s %s b %s %s %s %s %s %s l %s %s b %s %s 0 %s 0 %s l 0 %s b 0 %s %s 0 %s 0'):format(
    n(r), n(w - r), n(w - k), n(w), n(k), n(w), n(r), n(w), n(h - r), n(w), n(h - k), n(w - k), n(h), n(w - r), n(h),
    n(r), n(h), n(k), n(h), n(h - k), n(h - r), n(r), n(k), n(k), n(r))
end

--- The same box as shapes, for a line along its edge.
function path.frame(w, h, r)
  r = math.min(r or 0, w / 2, h / 2)
  local text = ('M%f 0H%fA%f %f 0 0 1 %f %fV%fA%f %f 0 0 1 %f %fH%fA%f %f 0 0 1 0 %fV%fA%f %f 0 0 1 %f 0Z'):format(
    r, w - r, r, r, w, r, h - r, r, r, w - r, h, r, r, r, h - r, r, r, r, r)
  return path.parse(text)
end

return path
