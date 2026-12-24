--- Menus: the one of the right button, and the lists of the panes.
--- An item is { label, act, keys, on, items, line, disabled, head, symbol }.
local draw = require 'draw'
local ui = require 'ui'

local menu = {}
--- The open menus, from the first to the innermost: { items, x, y, w, h, chosen, scroll }.
local open = {}
local ROW, LINE, HEAD, PAD = 25, 11, 24, 6

local function height_of(item) return item.line and LINE or item.head and HEAD or ROW end

local function measure(items)
  local w, h, has_mark = 0, PAD * 2, false
  for _, item in ipairs(items) do
    h = h + height_of(item)
    if item.on ~= nil or item.symbol then has_mark = true end
    if item.label then
      w = math.max(w, draw.width(item.label, item.head and 11 or 13) + (item.keys and draw.width(item.keys, 12) + 26 or 0) + (item.items and 20 or 0))
    end
  end
  return w + 28 + (has_mark and 18 or 0), h, has_mark
end

local function place(items, x, y, least)
  local w, h, has_mark = measure(items)
  w = math.min(math.max(w, least or 150), 380, ui.w - 12)
  local shown = math.min(h, ui.h - 12)
  return { items = items, w = w, h = shown, full = h, has_mark = has_mark, scroll = 0,
    x = math.max(6, math.min(x, ui.w - w - 6)), y = math.max(6, math.min(y, ui.h - shown - 6)) }
end

function menu.close()
  open = {}
  ui.close('menu')
end

local function act(item)
  if item.disabled or item.items or not item.act then return end
  if item.stays then
    item.act()
    return ui.dirty('menu')
  end
  menu.close()
  item.act()
end

local function enter(level, at)
  local list = open[level]
  if list.chosen == at and (open[level + 1] == nil) == (list.items[at].items == nil) then return end
  list.chosen = at
  while #open > level do table.remove(open) end
  local item = list.items[at]
  if item.items then
    local items = type(item.items) == 'function' and item.items() or item.items
    local child = place(items, list.x + list.w - 4, list.tops[at] - PAD)
    if list.x + list.w - 4 + child.w > ui.w - 6 then child.x = math.max(6, list.x - child.w + 4) end
    open[level + 1] = child
  end
  ui.dirty('menu')
end

local function draw_list(c, level, list)
  c:glass(list.x, list.y, list.w, list.h, 11, { opacity = 0.94 })
  c:hit('menu' .. level, list.x, list.y, list.w, list.h, { wheel = function(steps)
    list.scroll = math.max(0, math.min(list.full - list.h, list.scroll - steps * ROW))
    ui.dirty('menu')
  end })
  list.tops = {}
  c:clipped(list.x, list.y + 1, list.w, list.h - 2, function()
    local y = list.y + PAD - list.scroll
    for at, item in ipairs(list.items) do
      local h = height_of(item)
      list.tops[at] = y
      if y + h > list.y and y < list.y + list.h then
        local left = list.x + 14 + (list.has_mark and 18 or 0)
        if item.line then
          c:box(list.x + 12, y + h / 2 - 0.500, list.w - 24, 1, 0, { fill = '#ffffff', opacity = 0.13 })
        elseif item.head then
          c:text(list.x + 14, y + h / 2 + 1, item.label, { size = 11, weight = 600, opacity = 0.5, room = list.w - 28 })
        else
          local lit = list.chosen == at and not item.disabled
          if lit then c:box(list.x + 5, y, list.w - 10, h, 6, { fill = '#0a84ff' }) end
          local strength = item.disabled and 0.35 or 0.96
          if item.on then c:symbol('check', list.x + 17, y + h / 2, 13, { weight = 2.600, opacity = strength }) end
          if item.symbol then c:symbol(item.symbol, list.x + 18, y + h / 2, 15, { opacity = strength }) end
          local keys = item.keys and draw.width(item.keys, 12) + 14 or 0
          c:text(left, y + h / 2, item.label, { size = 13, opacity = strength, room = list.w - (left - list.x) - 14 - keys - (item.items and 14 or 0) })
          if item.keys then c:text(list.x + list.w - 14, y + h / 2, item.keys, { size = 12, align = 6, opacity = lit and 0.9 or 0.45 }) end
          if item.items then c:symbol('chevron', list.x + list.w - 14, y + h / 2, 13, { opacity = strength, weight = 2.200 }) end
          c:hit(level .. ':' .. at, list.x, y, list.w, h, {
            enter = function() enter(level, at) end, click = function() act(item) end })
        end
      end
      y = y + h
    end
  end)
end

ui.layer('menu', { z = 50, fade = 0.09, modal = true, on_close = function() open = {} end, draw = function(c)
  for level, list in ipairs(open) do draw_list(c, level, list) end
end })

--- Opens a menu with its corner at this place.
function menu.show(items, x, y, least)
  open = { place(items, x, y, least) }
  ui.open('menu')
  ui.dirty('menu')
end

--- Keys while a menu is open.
function menu.key(name)
  local level = #open
  local list = open[level]
  if not list then return end
  local function step(by)
    local at = list.chosen or (by > 0 and 0 or #list.items + 1)
    repeat at = at + by until not list.items[at] or not (list.items[at].line or list.items[at].head or list.items[at].disabled)
    if not list.items[at] then return end
    list.chosen = at
    ui.dirty('menu')
  end
  if name == 'DOWN' then step(1)
  elseif name == 'UP' then step(-1)
  elseif name == 'LEFT' or name == 'ESC' then
    if level > 1 then
      table.remove(open)
      ui.dirty('menu')
    elseif name == 'ESC' then menu.close() end
  elseif list.chosen then
    local item = list.items[list.chosen]
    if item.items then
      enter(level, list.chosen)
      if open[level + 1] then open[level + 1].chosen = 1 end
    elseif name == 'ENTER' then act(item) end
  end
end

return menu
