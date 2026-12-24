--- What appears beside the pointer: names of buttons, and the time and picture above the time line.
local app = require 'app'
local bar = require 'bar'
local draw = require 'draw'
local thumbs = require 'thumbs'
local ui = require 'ui'
local widgets = require 'widgets'
local words = require 'words'

local hover = {}
local state = app.state
local ID = 1
local shown

local function hide_picture()
  if shown then mp.commandv('overlay-remove', ID) end
  shown = nil
end

ui.layer('peek', { z = 25, draw = function(c)
  local x, y, w = bar.line()
  local at = widgets.clamp((ui.x - x) / w, 0, 1)
  local seconds = at * (state.duration or 0)
  local px = x + w * at
  local text = words.clock(seconds)
  for index = #state.chapters, 1, -1 do
    local chapter = state.chapters[index]
    if chapter.time <= seconds then
      if chapter.title and chapter.title ~= '' then text = text .. '  ' .. draw.fit(chapter.title, 11.5, 190) end
      break
    end
  end
  local wide = draw.width(text, 11.5) + 20
  local small = bar.is_small()
  local below = small and y - 14 or y - 62
  local thumb = not small and thumbs.works() and thumbs.at(seconds, ui.unit, function() if ui.is_open('peek') then ui.dirty('peek') end end)
  if thumb then
    local tw, th = thumb.w / ui.unit, thumb.h / ui.unit
    local pixel_x = math.floor(widgets.clamp(px - tw / 2, 8, ui.w - tw - 8) * ui.unit + 0.5)
    local pixel_y = math.floor((below - th - 30) * ui.unit + 0.5)
    local left, top = pixel_x / ui.unit, pixel_y / ui.unit
    c:box(left - 1, top + 5, tw + 2, th, 8, { fill = '#000000', opacity = 0.45, blur = 10 })
    c:box(left - 1.5, top - 1.5, tw + 3, th + 3, 8.5, { fill = '#ffffff', opacity = 0.9 })
    c:box(left, top, tw, th, 6, { fill = '#000000' })
    local key = table.concat({ thumb.file, pixel_x, pixel_y }, ' ')
    if key ~= shown then
      mp.command_native_async({ name = 'overlay-add', id = ID, x = pixel_x, y = pixel_y, file = thumb.file, offset = 0, fmt = 'bgra', w = thumb.w, h = thumb.h, stride = thumb.w * 4 }, function() end)
      shown = key
    end
  else
    hide_picture()
  end
  local left = widgets.clamp(px - wide / 2, 8, ui.w - wide - 8)
  c:glass(left, below - 24, wide, 24, 12, { shadow = 0.2, opacity = 0.9 })
  c:text(left + wide / 2, below - 12, text, { size = 11.5, weight = 600, align = 5 })
end, on_close = hide_picture })

ui.layer('tip', { z = 55, fade = 0.12, draw = function(c)
  if not hover.tip then return end
  local text, at = hover.tip.text, hover.tip.hit
  local w = draw.width(text, 11.5) + 18
  local x = widgets.clamp((at.x + at.right) / 2 - w / 2, 6, ui.w - w - 6)
  local y = at.y - 32 > 36 and at.y - 32 or at.bottom + 8
  c:glass(x, y, w, 24, 7, { shadow = 0.2, opacity = 0.94 })
  c:text(x + w / 2, y + 12, text, { size = 11.5, align = 5 })
end })

local waiting
--- After each move of the pointer.
function hover.look()
  local over = ui.over
  local peek = over and over.id == 'line' and ui.inside and not state.idle or false
  if peek and ui.is_open('peek') then ui.dirty('peek') else ui.set('peek', peek) end
  local text = over and not ui.held and over.on.tip or nil
  if hover.tip and hover.tip.text == text then return end
  if waiting then waiting:kill() end
  waiting, hover.tip = nil, nil
  ui.close('tip')
  if not text then return end
  waiting = mp.add_timeout(0.6, function()
    if ui.over and ui.over.on.tip == text and not ui.held then
      hover.tip = { text = text, hit = ui.over }
      ui.open('tip')
    end
  end)
end

return hover
