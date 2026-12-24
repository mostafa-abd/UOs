--- Buttons, sliders, switches and the like, in the look of the shell.
local draw = require 'draw'
local ui = require 'ui'

local Canvas = draw.Canvas
local widgets = { ACCENT = '#0a84ff', WHITE = '#ffffff' }

local function clamp(value, low, high) return math.max(low, math.min(high, value)) end
widgets.clamp = clamp

--- A symbol that can be pressed. options: { size, box, color, opacity, on, disabled, tip, right }
function Canvas:button(id, symbol, x, y, act, options)
  options = options or {}
  local box = options.box or 30
  local size = options.size or 18
  if not options.disabled then
    local lit = self:holds(id) and 0.2 or self:hovers(id) and 0.12 or options.on and 0.14 or 0
    if lit > 0 then self:box(x - box / 2, y - box / 2, box, box, options.round or box / 2, { fill = '#ffffff', opacity = lit }) end
    self:hit(id, x - box / 2, y - box / 2, box, box, { click = act, tip = options.tip, right = options.right, enter = options.enter })
  end
  self:symbol(symbol, x, y, self:holds(id) and size * 0.92 or size, {
    color = options.on and options.on_color or options.color, weight = options.weight, opacity = options.disabled and 0.3 or options.opacity or 0.95 })
end

--- A button with words. options: { w, h, main, danger, size, align, disabled }
function Canvas:label(id, text, x, y, act, options)
  options = options or {}
  local size = options.size or 12.5
  local h = options.h or 28
  local w = options.w or draw.width(text, size) + 28
  local fill = options.danger and '#ff453a' or options.main and widgets.ACCENT or '#ffffff'
  local strength = (options.main or options.danger) and (self:holds(id) and 0.75 or self:hovers(id) and 0.92 or 1)
    or (self:holds(id) and 0.24 or self:hovers(id) and 0.18 or 0.12)
  self:box(x, y, w, h, options.r or h / 2, { fill = fill, opacity = options.disabled and 0.06 or strength })
  if options.symbol then self:symbol(options.symbol, x + 17, y + h / 2, 14) end
  self:text(x + (options.symbol and (w + 14) / 2 or w / 2), y + h / 2, text, {
    size = size, weight = 550, align = 5, room = w - 12, opacity = options.disabled and 0.35 or 0.96 })
  if not options.disabled then self:hit(id, x, y, w, h, { click = act, tip = options.tip }) end
  return w
end

--- `value` goes from 0 to 1. options: { h, knob, mark, middle, fill, on_end, tip }
function Canvas:slider(id, x, y, w, value, change, options)
  options = options or {}
  local h = options.h or 4
  local active = self:hovers(id) or self:holds(id)
  value = clamp(value or 0, 0, 1)
  local at = x + w * value
  self:box(x, y - h / 2, w, h, h / 2, { fill = '#ffffff', opacity = 0.2 })
  local from = options.middle and x + w * options.middle or x
  if math.abs(at - from) > 0.5 then
    self:box(math.min(from, at), y - h / 2, math.abs(at - from), h, options.middle and 0 or h / 2, { fill = options.fill or '#ffffff', opacity = options.strength or 0.92 })
  end
  if options.mark then self:box(x + w * options.mark - 0.75, y - h / 2 - 3, 1.5, h + 6, 0.75, { fill = '#ffffff', opacity = 0.45 }) end
  local knob = options.knob or 13
  if knob > 0 and (options.always ~= false or active) then
    self:box(at - knob / 2, y - knob / 2 + 1, knob, knob, knob / 2, { fill = '#000000', opacity = 0.3, blur = 2 })
    self:box(at - knob / 2, y - knob / 2, knob, knob, knob / 2, { fill = '#ffffff' })
  end
  local left = x + self.dx
  local function set(px) change(clamp((px - left) / w, 0, 1)) end
  self:hit(id, x - 8, y - 11, w + 16, 22, { down = set, drag = set, up = options.on_end, wheel = options.wheel, double = options.reset })
end

--- The same, standing. `value` goes from -1 to 1 with nothing in the middle.
function Canvas:fader(id, x, y, h, value, change)
  value = clamp(value, -1, 1)
  local middle, at = y + h / 2, y + h / 2 * (1 - value)
  self:box(x - 1.5, y, 3, h, 1.5, { fill = '#ffffff', opacity = 0.18 })
  self:box(x - 1.5, math.min(at, middle), 3, math.abs(at - middle), 0, { fill = widgets.ACCENT })
  self:box(x - 6, at - 6 + 1, 12, 12, 6, { fill = '#000000', opacity = 0.3, blur = 2 })
  self:box(x - 6, at - 6, 12, 12, 6, { fill = '#ffffff', opacity = self:hovers(id) and 1 or 0.94 })
  local top = y + self.dy
  local function set(_, py) change(clamp(1 - 2 * (py - top) / h, -1, 1)) end
  self:hit(id, x - 12, y - 8, 24, h + 16, { down = set, drag = set, wheel = function(steps) change(clamp(value + steps / 12, -1, 1)) end })
end

function Canvas:switch(id, x, y, value, change)
  local w, h = 34, 20
  self:box(x, y - h / 2, w, h, h / 2, { fill = value and widgets.ACCENT or '#ffffff', opacity = value and 1 or 0.22 })
  local at = value and x + w - h + 2 or x + 2
  self:box(at, y - h / 2 + 3, h - 4, h - 4, (h - 4) / 2, { fill = '#000000', opacity = 0.25, blur = 2 })
  self:box(at, y - h / 2 + 2, h - 4, h - 4, (h - 4) / 2, { fill = '#ffffff' })
  self:hit(id, x - 4, y - 14, w + 8, 28, { click = function() change(not value) end })
end

--- choices: { { value, 'Name' }, … }. A name that begins with ":" is a symbol.
function Canvas:segments(id, x, y, w, choices, value, change, options)
  options = options or {}
  local h = options.h or 26
  self:box(x, y, w, h, h / 2, { fill = '#ffffff', opacity = 0.1 })
  local each = w / #choices
  for at, choice in ipairs(choices) do
    local left = x + (at - 1) * each
    local chosen, name = choice[1] == value, choice[2]
    local part = id .. at
    if chosen then
      self:box(left + 2, y + 2.500, each - 4, h - 4, h / 2 - 2, { fill = '#000000', opacity = 0.2, blur = 2 })
      self:box(left + 2, y + 2, each - 4, h - 4, h / 2 - 2, { fill = '#ffffff', opacity = 0.24 })
    elseif self:hovers(part) then
      self:box(left + 2, y + 2, each - 4, h - 4, h / 2 - 2, { fill = '#ffffff', opacity = 0.08 })
    end
    if name:sub(1, 1) == ':' then
      self:symbol(name:sub(2), left + each / 2, y + h / 2, 15, { opacity = chosen and 1 or 0.75 })
    else
      self:text(left + each / 2, y + h / 2, name, { size = 11.5, weight = chosen and 600 or 500, align = 5, room = each - 6, opacity = chosen and 1 or 0.8 })
    end
    self:hit(part, left, y, each, h, { click = function() change(choice[1]) end, tip = choice[3] })
  end
end

--- Shows what is chosen, and opens a menu with the others.
function Canvas:choice(id, x, y, w, text, open)
  local h = 26
  self:box(x, y, w, h, 7, { fill = '#ffffff', opacity = self:hovers(id) and 0.17 or 0.11 })
  self:text(x + 10, y + h / 2, text, { size = 12, weight = 500, room = w - 34 })
  self:symbol('updown', x + w - 14, y + h / 2, 13, { opacity = 0.8, weight = 2.200 })
  local left, top = x + self.dx, y + self.dy + h + 4
  self:hit(id, x, y, w, h, { click = function() open(left, top, w) end })
end

--- "−  0.1 s  +"
function Canvas:stepper(id, x, y, w, text, step, reset)
  local h = 26
  self:box(x, y, w, h, h / 2, { fill = '#ffffff', opacity = 0.1 })
  self:button(id .. '-', 'minus', x + 14, y + h / 2, function() step(-1) end, { box = 22, size = 12, weight = 2.400 })
  self:button(id .. '+', 'plus', x + w - 14, y + h / 2, function() step(1) end, { box = 22, size = 12, weight = 2.400 })
  self:text(x + w / 2, y + h / 2, text, { size = 12, weight = 550, align = 5, room = w - 60 })
  self:hit(id, x + 28, y, w - 56, h, { click = reset, wheel = step, tip = 'Click to reset' })
end

--- A field to type in. `field` is { text, caret, hint }.
function Canvas:field(id, x, y, w, field, options)
  options = options or {}
  local h = options.h or 30
  self:box(x, y, w, h, 8, { fill = '#000000', opacity = 0.28, edge = field.focused and widgets.ACCENT or '#ffffff', edge_opacity = field.focused and 0.9 or 0.14, edge_width = field.focused and 1.500 or 1 })
  local left = x + 10
  if options.symbol then
    self:symbol(options.symbol, x + 16, y + h / 2, 14, { opacity = 0.6 })
    left = x + 30
  end
  local room = w - (left - x) - 12
  local size = 13
  if field.text == '' then
    self:text(left, y + h / 2, field.hint or '', { size = size, opacity = 0.42, room = room })
    if field.focused then self:box(left, y + 7, 1.500, h - 14, 0.75, { fill = widgets.ACCENT }) end
  else
    -- The end that is typed at stays in view.
    local before = field.text:sub(1, field.caret)
    local shift = math.max(0, draw.width(before, size) - room)
    self:clipped(left, y, room + 4, h, function() self:text(left - shift, y + h / 2, field.text, { size = size }) end)
    if field.focused and not field.text:find('[\216-\219]') then
      self:box(left - shift + draw.width(before, size), y + 7, 1.500, h - 14, 0.75, { fill = widgets.ACCENT })
    end
  end
  self:hit(id, x, y, w, h, { click = options.click })
end

--- Content that is higher than its place. `scroll` is { y = 0 }. `inside(canvas)` returns its height.
function Canvas:scroll(id, x, y, w, h, scroll, inside)
  self:hit(id, x, y, w, h, { wheel = function(steps)
    local most = math.max(0, (scroll.height or 0) - h)
    scroll.y = clamp(scroll.y - steps * 44, 0, most)
    ui.dirty(self.layer.name)
  end })
  self:clipped(x, y, w, h, function()
    local dy = self.dy
    self.dy = dy + y - scroll.y
    scroll.height = inside(self)
    self.dy = dy
  end)
  local most = math.max(0, scroll.height - h)
  if scroll.y > most then
    scroll.y = most
    ui.dirty(self.layer.name)
  end
  if most > 0 then
    local size = math.max(24, h * h / scroll.height)
    self:box(x + w - 5, y + 2 + (h - size - 4) * scroll.y / most, 3, size, 1.500, { fill = '#ffffff', opacity = 0.28 })
  end
end

return widgets
