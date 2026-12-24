--- One short message at the top, such as "Volume 80%".
local draw = require 'draw'
local ui = require 'ui'

local toast = {}
local current, turn = nil, 0

ui.layer('toast', { z = 60, fade = 0.16, draw = function(c)
  if not current then return end
  local size = 13
  local text = draw.fit(current.text, size, ui.w - 90)
  local w = draw.width(text, size) + (current.symbol and 54 or 32) + (current.level and 104 or 0)
  local button = current.button and draw.width(current.button, 12) + 20 or 0
  w = w + (button > 0 and button + 4 or 0)
  local x, y, h = (ui.w - w) / 2, 40, 34
  c:glass(x, y, w, h, h / 2)
  local left = x + 16
  if current.symbol then
    c:symbol(current.symbol, x + 23, y + h / 2, 16)
    left = x + 38
  end
  c:text(left, y + h / 2, text, { size = size, weight = 550 })
  if current.level then
    local from = x + w - 114
    c:box(from, y + h / 2 - 2, 98, 4, 2, { fill = '#ffffff', opacity = 0.2 })
    c:box(from, y + h / 2 - 2, 98 * math.max(0, math.min(1, current.level)), 4, 2, { fill = current.color or '#ffffff' })
  end
  if button > 0 then
    c:label('act', current.button, x + w - button - 6, y + 6, function()
      ui.close('toast')
      current.act()
    end, { w = button, h = 22, size = 12 })
  end
end })

--- options: { symbol, level = 0…1, color, seconds, button, act }
function toast.say(text, options)
  current = options or {}
  current.text = text
  turn = turn + 1
  local mine = turn
  ui.open('toast')
  ui.host.after(current.seconds or 1.400, function()
    if mine == turn then ui.close('toast') end
  end)
end

return toast
