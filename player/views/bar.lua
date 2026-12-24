--- The controls that fade: the buttons of the window, the title, and the pane with the time line.
local app = require 'app'
local draw = require 'draw'
local ui = require 'ui'
local widgets = require 'widgets'
local words = require 'words'

local bar = { hover = nil }
local clamp = widgets.clamp

--- The place of the pane: x, y, width, height.
function bar.place()
  local w = math.min(500, ui.w - 24)
  return (ui.w - w) / 2, ui.h - 92 - (app.state.full and 34 or 18), w, 92
end

--- A small window has only a few buttons over the picture.
function bar.is_small() return app.state.mini or ui.w < 400 or ui.h < 220 end

local function run(id) return function() app.run(id) end end

--- Close, minimize and full screen, as every window of the system has them.
local function lights(c)
  local over = c:hovers('close') or c:hovers('minimize') or c:hovers('zoom')
  local kinds = {
    { 'close', '#ff5f57', '#7d1712', 'close', 'close' },
    { 'minimize', '#febc2e', '#8a5a00', 'minus', 'minimize' },
    { 'zoom', '#28c840', '#0b5a17', 'full', 'fullscreen' },
  }
  for at, kind in ipairs(kinds) do
    local x = 18 + (at - 1) * 20
    local color = ui.focused == false and not over and '#7a7a80' or kind[2]
    c:box(x - 6, 12, 12, 12, 6, { fill = color, edge = '#000000', edge_opacity = 0.14, edge_width = 0.5 })
    if over then c:symbol(kind[4], x, 18, kind[4] == 'full' and 9 or 8.500, { color = kind[3], weight = 3.600 }) end
    c:hit(kind[1], x - 10, 5, 20, 26, { click = run(kind[5]) })
  end
end

local function volume_symbol()
  local state = app.state
  if state.mute or state.volume == 0 then return 'mute' end
  return state.volume < 50 and 'quiet' or 'volume'
end

--- 100 of 200 sits at two thirds, because the louder half is rarely needed.
local EDGE = 2 / 3
function bar.volume_to_place(volume) return volume <= 100 and volume / 100 * EDGE or EDGE + (volume - 100) / 100 * (1 - EDGE) end
function bar.place_to_volume(place)
  if math.abs(place - EDGE) < 0.025 then return 100 end
  return math.floor((place <= EDGE and place / EDGE * 100 or 100 + (place - EDGE) / (1 - EDGE) * 100) + 0.5)
end

local function top(c)
  c:box(-60, -70, ui.w + 120, 100, 0, { fill = '#000000', opacity = 0.42, blur = 16 })
  if not app.state.full then lights(c) end
  if not app.state.idle and app.state.kind ~= 'music' then
    local title = app.state.title or ''
    c:text(ui.w / 2, 18.800, title, { size = 13, weight = 600, align = 5, room = ui.w - 190, color = '#000000', opacity = 0.5, blur = 2 })
    c:text(ui.w / 2, 18, title, { size = 13, weight = 600, align = 5, room = ui.w - 190, opacity = 0.95 })
  end
end

local function buttons(c, x, y, w)
  local state = app.state
  local row = y + 32
  c:button('mute', volume_symbol(), x + 26, row, run('mute'), { size = 17 })
  local wide = w > 440
  if wide then
    c:slider('volume', x + 46, row, 78, bar.volume_to_place(state.volume), function(value) app.set_volume(bar.place_to_volume(value)) end, {
      knob = 11, h = 3.500, mark = EDGE, fill = state.volume > 100 and '#ff9f0a' or nil,
      wheel = function(steps) app.set_volume(state.volume + steps * 5) end })
  end
  local middle = x + w / 2
  local many = #state.playlist > 1
  c:button('back', 'behind', middle - 46, row, run('back-10'), { size = 21, box = 34, tip = 'Back 10 seconds' })
  c:text(middle - 45.800, row + 0.800, '10', { size = 6.800, weight = 700, align = 5, opacity = 0.95 })
  c:button('play', state.pause and 'play' or 'pause', middle, row, run('play-pause'), { size = 29, box = 44 })
  c:button('ahead', 'ahead', middle + 46, row, run('ahead-10'), { size = 21, box = 34, tip = 'Forward 10 seconds' })
  c:text(middle + 46.200, row + 0.800, '10', { size = 6.800, weight = 700, align = 5, opacity = 0.95 })
  if many and wide then
    c:button('previous', 'prev', middle - 84, row, run('previous'), { size = 16, tip = 'Previous' })
    c:button('next', 'next', middle + 84, row, run('next'), { size = 16, tip = 'Next' })
  end
  local tools = {
    { 'full', state.full and 'small' or 'large', 'fullscreen', state.full and 'Leave full screen' or 'Full screen' },
    { 'mini', 'mini', 'mini', 'Small window on top' },
    { 'adjust', 'adjust', nil, 'Picture, sound and subtitles', 'adjust' },
    { 'list', 'list', nil, 'Playlist and chapters', 'list' },
  }
  for at, tool in ipairs(tools) do
    if wide or at ~= 2 then
      local column = wide and at or at > 2 and at - 1 or at
      c:button(tool[1], tool[2], x + w - 25 - (column - 1) * 31, row, tool[3] and run(tool[3]) or function() app.panel_group(tool[5]) end, {
        size = 17, box = 28, tip = tool[4], on = tool[5] ~= nil and app.panel_is(tool[5]) })
    end
  end
end

--- Where the time line is, for the pictures above it.
function bar.line()
  local x, y, w = bar.place()
  if bar.is_small() then return 14, ui.h - 16, ui.w - 28 end
  local side = (app.state.duration or 0) >= 3600 and 62 or 50
  return x + side, y + 70, w - 2 * side
end

--- Everything that changes while playing. It is a layer of its own, so the rest is not drawn again.
local function time(c)
  local state = app.state
  local x, y, w = bar.line()
  local length, now = state.duration or 0, bar.dragged or state.position or 0
  local part = length > 0 and clamp(now / length, 0, 1) or 0
  local over = c:hovers('line') or c:holds('line')
  local h = over and 6 or 4
  c:box(x, y - h / 2, w, h, h / 2, { fill = '#ffffff', opacity = 0.2 })
  if length > 0 then
    if state.cached and state.cached > now then
      c:box(x, y - h / 2, w * clamp(state.cached / length, 0, 1), h, h / 2, { fill = '#ffffff', opacity = 0.16 })
    end
    c:box(x, y - h / 2, w * part, h, h / 2, { fill = '#ffffff', opacity = 0.95 })
    for _, chapter in ipairs(state.chapters) do
      if chapter.time > 1 and chapter.time < length - 1 then
        c:box(x + w * chapter.time / length - 1, y - h / 2, 2, h, 0, { fill = '#000000', opacity = 0.55 })
      end
    end
    if state.a then
      local from, to = x + w * clamp(state.a / length, 0, 1), x + w * clamp((state.b or now) / length, 0, 1)
      c:box(from, y - h / 2, math.max(0, to - from), h, 0, { fill = '#ffd60a', opacity = 0.75 })
      c:box(from - 1, y - 6, 2, 12, 1, { fill = '#ffd60a' })
      if state.b then c:box(to - 1, y - 6, 2, 12, 1, { fill = '#ffd60a' }) end
    end
    local knob = over and 14 or 12
    c:box(x + w * part - knob / 2, y - knob / 2 + 1, knob, knob, knob / 2, { fill = '#000000', opacity = 0.35, blur = 2 })
    c:box(x + w * part - knob / 2, y - knob / 2, knob, knob, knob / 2, { fill = '#ffffff' })
  end
  if not bar.is_small() then
    local live = length <= 0
    c:text(x - 10, y, words.clock(now), { size = 11, weight = 550, align = 6, opacity = 0.85 })
    c:text(x + w + 10, y, live and 'Live' or app.prefs.show_length and words.clock(length) or words.clock(now - length), { size = 11, weight = 550, align = 4, opacity = 0.85 })
    if not live then c:hit('left', x + w + 6, y - 10, 50, 20, { click = function() app.set_pref('show_length', not app.prefs.show_length) end }) end
  end
  if length > 0 then
    local function at(px) return clamp((px - x) / w, 0, 1) * length end
    c:hit('line', x - 6, y - 10, w + 12, 20, {
      down = function(px) bar.dragged = at(px); app.seek(bar.dragged, true) end,
      drag = function(px) bar.dragged = at(px); app.seek(bar.dragged, true); ui.dirty('time') end,
      up = function(px) bar.dragged = nil; app.seek(at(px)); ui.dirty('time') end,
      wheel = function(steps) app.seek(now + steps * 5) end,
    })
  end
end

--- What a small window shows: buttons in the middle, and the time line at the lower edge.
local function small(c)
  c:box(0, 0, ui.w, ui.h, 0, { fill = '#000000', opacity = 0.3 })
  local middle, y = ui.w / 2, ui.h / 2 - 4
  c:button('back', 'behind', middle - 54, y, run('back-10'), { size = 24, box = 38 })
  c:text(middle - 53.800, y + 0.800, '10', { size = 7.500, weight = 700, align = 5 })
  c:button('play', app.state.pause and 'play' or 'pause', middle, y, run('play-pause'), { size = 36, box = 54 })
  c:button('ahead', 'ahead', middle + 54, y, run('ahead-10'), { size = 24, box = 38 })
  c:text(middle + 54.200, y + 0.800, '10', { size = 7.500, weight = 700, align = 5 })
  if app.state.mini then
    c:button('return', 'mini', ui.w - 22, 20, run('mini'), { size = 17, tip = 'Back to the large window' })
  end
end

ui.layer('bar', { z = 20, fade = 0.18, draw = function(c)
  if app.state.idle then return lights(c) end
  if bar.is_small() then
    small(c)
    return lights(c)
  end
  top(c)
  local x, y, w, h = bar.place()
  c:glass(x, y, w, h, 24)
  -- A click on the pane beside its buttons does nothing, and the wheel changes the volume.
  c:hit('pane', x, y, w, h, {})
  buttons(c, x, y, w)
end })

ui.layer('time', { z = 21, fade = 0.18, draw = function(c)
  if not app.state.idle then time(c) end
end })

--- Shows the controls for a while. They stay as long as the pointer is on them.
local ends = 0
function bar.wake(seconds)
  ends = ui.host.time() + (seconds or 2.200)
  if not ui.is_open('bar') then
    app.look_at_time()
    ui.open('bar')
    ui.open('time')
    app.on_bar(true)
  end
end

function bar.rest()
  if app.state.idle or app.state.kind == 'music' then return bar.wake() end
  if ui.held or bar.dragged or app.is_busy() then return end
  if ui.over and (ui.over.layer.name == 'bar' or ui.over.layer.name == 'time') then return end
  if ui.host.time() < ends then return end
  if ui.is_open('bar') then
    ui.close('bar')
    ui.close('time')
    app.on_bar(false)
  end
end

--- When the pointer leaves the window, there is nothing to wait for.
function bar.leave() ends = math.min(ends, ui.host.time() + 0.500) end

return bar
