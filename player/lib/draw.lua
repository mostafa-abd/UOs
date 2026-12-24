--- Collects shapes, symbols and texts for one layer of the picture, in the language ASS.
--- All sizes are those of the design. `canvas.unit` says how many pixels one of them has.
local path = require 'path'
local symbols = require 'symbols'
local widths = require 'widths'

local draw = {}
draw.FONT = 'Inter'

local Canvas = {}
Canvas.__index = Canvas
draw.Canvas = Canvas

function draw.canvas(unit, fade)
  return setmetatable({ unit = unit or 1, fade = fade or 1, dx = 0, dy = 0, lines = {} }, Canvas)
end

--- "#rrggbb" becomes the order that ASS wants.
local function color(text)
  local r, g, b = text:match('^#(%x%x)(%x%x)(%x%x)$')
  return b .. g .. r
end

--- `opacity` is 0 for nothing and 1 for solid.
function Canvas:alpha(opacity) return ('%02X'):format(math.floor(255 - 255 * math.max(0, math.min(1, opacity * self.fade)) + 0.5)) end

local function pixels(value) return ('%.2f'):format(value) end

function Canvas:add(line)
  if self.window then
    local x, y, w, h = (table.unpack or unpack)(self.window)
    local u = self.unit
    line = ('{\\clip(%d,%d,%d,%d)}'):format(math.floor(x * u), math.floor(y * u), math.ceil((x + w) * u), math.ceil((y + h) * u)) .. line
  end
  self.lines[#self.lines + 1] = line
end

function Canvas:place(x, y) return pixels((x + self.dx) * self.unit) .. ',' .. pixels((y + self.dy) * self.unit) end

--- What `inside` draws, and where it can be clicked, is cut to this box.
function Canvas:clipped(x, y, w, h, inside)
  local before = self.window
  x, y = x + self.dx, y + self.dy
  local right, bottom = x + w, y + h
  if before then
    x, y = math.max(x, before[1]), math.max(y, before[2])
    right, bottom = math.min(right, before[1] + before[3]), math.min(bottom, before[2] + before[4])
  end
  self.window = { x, y, math.max(0, right - x), math.max(0, bottom - y) }
  inside(self)
  self.window = before
end

--- look: { fill, opacity, edge, edge_opacity, edge_width, blur }
function Canvas:shape(x, y, drawing, look)
  local u = self.unit
  local border = look.edge and (look.edge_width or 1) * u or 0
  self:add(('{\\an7\\pos(%s)\\q2\\shad0\\bord%s\\blur%s\\1c&H%s&\\1a&H%s&\\3c&H%s&\\3a&H%s&\\p4}%s'):format(
    self:place(x, y), pixels(border), pixels((look.blur or 0) * u), color(look.fill or '#000000'),
    self:alpha(look.fill and (look.opacity or 1) or 0), color(look.edge or '#000000'),
    self:alpha(look.edge and (look.edge_opacity or 1) or 0), drawing))
end

function Canvas:box(x, y, w, h, r, look)
  if w <= 0 or h <= 0 then return end
  local u = self.unit
  self:shape(x, y, path.box(w * u, h * u, (r or 0) * u), look)
end

--- A pane of dark glass: a soft shadow, the pane, and an edge that is lit from above.
function Canvas:glass(x, y, w, h, r, look)
  look = look or {}
  self:box(x - 1, y + 5, w + 2, h, r + 1, { fill = '#000000', opacity = look.shadow or 0.34, blur = 14 })
  self:box(x, y, w, h, r, { fill = look.fill or '#1d1d20', opacity = look.opacity or 0.86, edge = '#000000', edge_opacity = 0.35, edge_width = 0.5 })
  self:line(path.frame(w - 1, h - 1, r - 0.5), x + 0.5, y + 0.5, 1, { color = '#ffffff', opacity = look.edge or 0.16, width = 1 })
end

local parsed = {}
local function symbol(name)
  if not parsed[name] then parsed[name] = path.parse(assert(symbols[name], 'no symbol ' .. name)) end
  return parsed[name]
end

--- Lines with round ends. `shapes` come from path.parse.
function Canvas:line(shapes, x, y, scale, look)
  local u = self.unit
  self:shape(x, y, path.line(shapes, scale * u), { edge = look.color, edge_opacity = look.opacity, edge_width = (look.width or 1.8) / 2, blur = look.blur })
end

--- A symbol in a square with this middle. Names in `symbols.solid` are filled.
function Canvas:symbol(name, x, y, size, look)
  look = look or {}
  local scale = size / 24
  local shapes = symbol(name)
  if symbols.solid[name] then
    self:shape(x - size / 2, y - size / 2, path.fill(shapes, scale * self.unit), {
      fill = look.color or '#ffffff', opacity = look.opacity, edge = look.color or '#ffffff', edge_opacity = look.opacity, edge_width = 0.9 * scale })
  else
    self:line(shapes, x - size / 2, y - size / 2, scale, { color = look.color or '#ffffff', opacity = look.opacity, width = (look.weight or 1.8) * scale })
  end
end

--- What the letters of a text would do in ASS is taken from them.
function draw.plain(text)
  return (tostring(text):gsub('[\r\n\t]', ' '):gsub('\\', '\\\226\129\160'):gsub('{', '\\{'):gsub('^ ', '\\h'))
end

local function letters(text) return text:gmatch('[%z\1-\127\194-\244][\128-\191]*') end

local function code(letter)
  local a, b, c, d = letter:byte(1, 4)
  if a < 0x80 then return a end
  if a < 0xE0 then return (a % 0x20) * 0x40 + (b or 0) % 0x40 end
  if a < 0xF0 then return (a % 0x10) * 0x1000 + (b or 0) % 0x40 * 0x40 + (c or 0) % 0x40 end
  return (a % 8) * 0x40000 + (b or 0) % 0x40 * 0x1000 + (c or 0) % 0x40 * 0x40 + (d or 0) % 0x40
end

local function width_of(letter)
  local number = code(letter)
  if widths[number] then return widths[number] end
  -- Marks of Arabic stand above the letter before them.
  if (number >= 0x64B and number <= 0x65F) or number == 0x200D or number == 0x200F or number == 0x200E then return 0 end
  if number >= 0x590 and number <= 0x8FF then return 50 end
  if number >= 0x1100 then return 100 end
  return 62
end

--- About how wide a text is.
function draw.width(text, size)
  local sum = 0
  for letter in letters(tostring(text)) do sum = sum + width_of(letter) end
  return sum * (size or 13) / 100
end

--- Cuts a text that does not fit and ends it with three dots.
function draw.fit(text, size, room)
  text = tostring(text)
  if draw.width(text, size) <= room then return text end
  local out, sum = {}, 80
  for letter in letters(text) do
    sum = sum + width_of(letter)
    if sum * size / 100 > room then break end
    out[#out + 1] = letter
  end
  return (table.concat(out):gsub('%s+$', '')) .. '\226\128\166'
end

--- look: { size, weight, color, opacity, align (as on the keys for numbers), room, shadow, font }
function Canvas:text(x, y, text, look)
  look = look or {}
  local size = look.size or 13
  if look.room then text = draw.fit(text, size, look.room) end
  -- ASS measures letters from the top to the bottom of the line, and Inter is 1.21 high.
  self:add(('{\\an%d\\pos(%s)\\q2\\fe-1\\fn%s\\fs%s\\b%d\\bord0\\shad0\\blur%s\\1c&H%s&\\1a&H%s&}%s'):format(
    look.align or 4, self:place(x, y), look.font or draw.FONT, pixels(size * 1.21 * self.unit), look.weight or 450, pixels((look.blur or 0) * self.unit),
    color(look.color or '#ffffff'), self:alpha(look.opacity or 1), look.raw and text or draw.plain(text)))
end

function Canvas:result() return table.concat(self.lines, '\n') end

return draw
