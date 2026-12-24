--- Layers above the picture. A layer draws itself as a whole and says where it can be clicked.
--- It is drawn again only when somebody calls ui.dirty, and sent to mpv only when it changed.
local draw = require 'draw'

local ui = { w = 0, h = 0, unit = 1, x = -1, y = -1, inside = false, layers = {}, order = {} }

--- The program around: main.lua fills these in, the tests use their own.
ui.host = {
  show = function() end, -- (layer, text of ASS or nil)
  after = function() end, -- (seconds, function)
  move_window = function() end,
  time = function() return 0 end,
}

local FADE_STEP = 1 / 30

--- options: { z, draw = function(canvas, layer), modal, fade = seconds, on_close }
function ui.layer(name, options)
  local layer = options
  layer.name, layer.amount, layer.goal, layer.hits = name, 0, 0, {}
  ui.layers[name] = layer
  ui.order[#ui.order + 1] = layer
  table.sort(ui.order, function(a, b) return a.z < b.z end)
  return layer
end

local planned = false
function ui.dirty(name)
  if name then
    ui.layers[name].old = true
  else
    for _, layer in ipairs(ui.order) do layer.old = true end
  end
  if planned then return end
  planned = true
  ui.host.after(0, function()
    planned = false
    ui.flush()
  end)
end

local function ease(amount) return 1 - (1 - amount) ^ 3 end

function ui.flush()
  if ui.w < 1 then return end
  local drawn = false
  for _, layer in ipairs(ui.order) do
    if layer.old then
      layer.old, drawn = false, true
      local text
      layer.hits = {}
      if layer.amount > 0 then
        local canvas = draw.canvas(ui.unit, ease(layer.amount))
        canvas.layer = layer
        layer.draw(canvas, layer)
        text = canvas:result()
      end
      if text ~= layer.sent then
        layer.sent = text
        ui.host.show(layer, text)
      end
    end
  end
  -- What is under the pointer can have moved.
  if drawn and not ui.held then ui.point() end
end

local ticking = false
local function tick()
  local moving = false
  for _, layer in ipairs(ui.order) do
    if layer.amount ~= layer.goal then
      local step = layer.fade and layer.fade > 0 and FADE_STEP / layer.fade or 1
      layer.amount = layer.goal > layer.amount and math.min(1, layer.amount + step) or math.max(0, layer.amount - step)
      ui.dirty(layer.name)
      moving = moving or layer.amount ~= layer.goal
    end
  end
  ticking = moving
  if moving then ui.host.after(FADE_STEP, tick) end
end

local function animate()
  if ticking then return end
  ticking = true
  tick()
end

function ui.open(name)
  local layer = ui.layers[name]
  if layer.goal == 1 then return ui.dirty(name) end
  layer.goal = 1
  animate()
  ui.dirty(name)
  ui.point()
end

function ui.close(name)
  local layer = ui.layers[name]
  if layer.goal == 0 then return end
  layer.goal, layer.hits = 0, {}
  if layer.on_close then layer.on_close() end
  animate()
  ui.point()
end

function ui.set(name, is_open) (is_open and ui.open or ui.close)(name) end
function ui.is_open(name) return ui.layers[name].goal == 1 end

--- Without waiting for the fading, for example when the window closes.
function ui.finish()
  for _, layer in ipairs(ui.order) do
    if layer.amount ~= layer.goal then
      layer.amount, layer.old = layer.goal, true
    end
  end
  ui.flush()
end

--- Sizes are in units of the design. `pixels` come from mpv.
function ui.resize(width, height, unit)
  if width == ui.pw and height == ui.ph and unit == ui.unit then return end
  ui.pw, ui.ph, ui.unit = width, height, unit
  ui.w, ui.h = width / unit, height / unit
  ui.dirty()
end

--- A place that can be clicked.
--- on: { click, down, drag, up, wheel, right, double, tip }
function draw.Canvas:hit(id, x, y, w, h, on)
  x, y = x + self.dx, y + self.dy
  local right, bottom = x + w, y + h
  if self.window then
    local cx, cy, cw, ch = self.window[1], self.window[2], self.window[3], self.window[4]
    x, y, right, bottom = math.max(x, cx), math.max(y, cy), math.min(right, cx + cw), math.min(bottom, cy + ch)
    if right <= x or bottom <= y then return end
  end
  local hits = self.layer.hits
  hits[#hits + 1] = { id = id, layer = self.layer, x = x, y = y, right = right, bottom = bottom, on = on or {} }
end

function draw.Canvas:hovers(id) return ui.over ~= nil and ui.over.id == id and ui.over.layer == self.layer end
function draw.Canvas:holds(id) return ui.held ~= nil and ui.held.id == id and ui.held.layer == self.layer end

--- The topmost place under the pointer. A modal layer hides all below it.
function ui.find(x, y)
  for at = #ui.order, 1, -1 do
    local layer = ui.order[at]
    if layer.goal == 1 then
      for index = #layer.hits, 1, -1 do
        local hit = layer.hits[index]
        if x >= hit.x and x < hit.right and y >= hit.y and y < hit.bottom then return hit end
      end
      if layer.modal then return { id = '', layer = layer, on = { click = function() ui.close(layer.name) end } } end
    end
  end
end

--- Finds out again what the pointer is on.
function ui.point()
  local found = ui.inside and ui.find(ui.x, ui.y) or nil
  local before = ui.over
  if before and found and before.id == found.id and before.layer == found.layer then
    ui.over = found
    return
  end
  ui.over = found
  if before then ui.dirty(before.layer.name) end
  if found then
    ui.dirty(found.layer.name)
    if found.on.enter then found.on.enter() end
  end
end

function ui.move(x, y, inside)
  ui.x, ui.y, ui.inside = x / ui.unit, y / ui.unit, inside
  if ui.held then
    if ui.held.on.drag then ui.held.on.drag(ui.x, ui.y) end
    return
  end
  if ui.pressed_at and not ui.moving then
    local dx, dy = ui.x - ui.pressed_at[1], ui.y - ui.pressed_at[2]
    if dx * dx + dy * dy > 16 then
      ui.moving = true
      ui.host.move_window()
    end
  end
  ui.point()
end

function ui.down()
  ui.point()
  ui.moving = false
  local hit = ui.over
  if not hit then
    ui.pressed_at = { ui.x, ui.y }
    return false
  end
  ui.held = hit
  if hit.on.down then hit.on.down(ui.x, ui.y) end
  ui.dirty(hit.layer.name)
  return true
end

--- Answers whether a click fell on the picture itself.
function ui.up()
  local hit = ui.held
  ui.held = nil
  local on_picture = ui.pressed_at ~= nil and not ui.moving
  ui.pressed_at, ui.moving = nil, false
  if not hit then return on_picture end
  if hit.on.up then hit.on.up(ui.x, ui.y) end
  ui.dirty(hit.layer.name)
  local now = ui.inside and ui.find(ui.x, ui.y)
  if hit.on.click and now and now.id == hit.id and now.layer == hit.layer then hit.on.click(ui.x, ui.y) end
  ui.point()
  return false
end

function ui.wheel(steps)
  local x, y = ui.x, ui.y
  for at = #ui.order, 1, -1 do
    local layer = ui.order[at]
    if layer.goal == 1 then
      for index = #layer.hits, 1, -1 do
        local hit = layer.hits[index]
        if hit.on.wheel and x >= hit.x and x < hit.right and y >= hit.y and y < hit.bottom then
          hit.on.wheel(steps)
          return true
        end
      end
      if layer.modal then return true end
    end
  end
  return false
end

return ui
