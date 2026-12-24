--- The pane at the right: picture, sound and subtitles, or the list, the chapters and the file.
local app = require 'app'
local draw = require 'draw'
local engine = require 'engine'
local menu = require 'menu'
local picture = require 'picture'
local places = require 'places'
local prefs = require 'prefs'
local sound = require 'sound'
local subs = require 'subs'
local ui = require 'ui'
local words = require 'words'

local panel = { pane = nil }
local state = app.state
local W, PAD = 304, 16
local scroll = { y = 0 }

local TABS = {
  adjust = { { 'picture', 'Picture' }, { 'sound', 'Sound' }, { 'subtitles', 'Subtitles' } },
  list = { { 'list', 'Playlist' }, { 'chapters', 'Chapters' }, { 'info', 'Info' } },
}
local GROUP = { picture = 'adjust', sound = 'adjust', subtitles = 'adjust', list = 'list', chapters = 'list', info = 'list' }

function panel.is(group) return ui.is_open('panel') and GROUP[panel.pane] == group end

function panel.toggle(pane)
  if ui.is_open('panel') and panel.pane == pane then return ui.close('panel') end
  panel.show(pane)
end

--- For the two buttons: opens the pane of this group that was open last.
local last = { adjust = 'picture', list = 'list' }
function panel.group(group)
  if panel.is(group) then return ui.close('panel') end
  panel.show(last[group])
end

function panel.show(pane)
  if panel.pane ~= pane then scroll.y = 0 end
  panel.pane = pane
  last[GROUP[pane]] = pane
  ui.open('panel')
  ui.dirty('bar')
end

--- A heading between groups of controls, with "Reset" when something is changed.
local function heading(c, y, text, reset)
  c:text(0, y + 8, text, { size = 11, weight = 650, opacity = 0.55 })
  if reset then
    local w = draw.width('Reset', 11)
    c:text(W - 2 * PAD, y + 8, 'Reset', { size = 11, weight = 600, align = 6, color = '#4aa3ff', opacity = c:hovers(text .. 'reset') and 1 or 0.9 })
    c:hit(text .. 'reset', W - 2 * PAD - w - 6, y - 2, w + 10, 20, { click = reset })
  end
  return y + 24
end

local function label(c, y, text, room) c:text(0, y, text, { size = 12.5, opacity = 0.95, room = room or 106 }) end

local INSIDE = W - 2 * PAD

--- A slider from -100 to 100, or from 0.
local function amount(c, y, name, text, from_zero)
  local value = picture.now[name]
  label(c, y + 10, text)
  c:text(INSIDE, y + 10, tostring(value), { size = 11, align = 6, opacity = value == 0 and 0.4 or 0.85 })
  c:slider(name, 92, y + 10, INSIDE - 92 - 38, from_zero and value / 100 or (value + 100) / 200, function(part)
    local new = from_zero and part * 100 or part * 200 - 100
    if not from_zero and math.abs(new) < 4 then new = 0 end
    picture.set(name, new)
  end, { middle = not from_zero and 0.5 or nil, reset = function() picture.set(name, 0) end,
    wheel = function(steps) picture.set(name, math.max(from_zero and 0 or -100, value + steps * 2)) end })
  return y + 27
end

local function options(list, value, change)
  local items = {}
  for _, choice in ipairs(list) do
    items[#items + 1] = { label = choice[2], on = choice[1] == value, act = function() change(choice[1]) end }
  end
  return items
end

local function name_in(list, value)
  for _, choice in ipairs(list) do
    if choice[1] == value then return choice[2] end
  end
  return tostring(value)
end

--- A name at the left and a list to choose from at the right.
local function choice(c, y, id, text, list, value, change)
  label(c, y + 13, text)
  c:choice(id, 110, y, INSIDE - 110, name_in(list, value), function(x, top, w) menu.show(options(list, value, change), x, top, w) end)
  return y + 34
end

local function switch(c, y, id, text, value, change)
  label(c, y + 13, text, 220)
  c:switch(id, INSIDE - 34, y + 13, value, change)
  return y + 32
end

local COLORS = { 'brightness', 'contrast', 'saturation', 'hue', 'gamma' }
local CLEAN = { 'sharpen', 'denoise', 'deinterlace', 'hdr' }
local SHAPE = { 'turn', 'wide', 'high', 'aspect', 'crop', 'zoom', 'x', 'y', 'fill' }

local function draw_picture(c)
  local now = picture.now
  local y = heading(c, 0, 'Colors', not picture.is_plain(COLORS) and function() picture.reset(COLORS) end or nil)
  y = amount(c, y, 'brightness', 'Brightness')
  y = amount(c, y, 'contrast', 'Contrast')
  y = amount(c, y, 'saturation', 'Saturation')
  y = amount(c, y, 'hue', 'Hue')
  y = amount(c, y, 'gamma', 'Gamma')
  y = heading(c, y + 8, 'Clean up', not picture.is_plain(CLEAN) and function() picture.reset(CLEAN) end or nil)
  y = amount(c, y, 'sharpen', 'Sharpness', true)
  y = amount(c, y, 'denoise', 'Less noise', true)
  y = choice(c, y + 2, 'deinterlace', 'Deinterlace', { { 'auto', 'Automatic' }, { 'yes', 'On' }, { 'no', 'Off' } }, now.deinterlace, function(value) picture.set('deinterlace', value) end)
  if state.gamma == 'pq' or state.gamma == 'hlg' then
    y = choice(c, y, 'hdr', 'HDR film', { { 'auto', 'For this display' }, { 'off', 'Unchanged' } }, now.hdr, function(value) picture.set('hdr', value) end)
  end
  y = heading(c, y + 8, 'Shape', not picture.is_plain(SHAPE) and function() picture.reset(SHAPE) end or nil)
  local each = INSIDE / 4
  for at, tool in ipairs({
    { 'turnLeft', 'turn-left', 'Turn left' }, { 'turnRight', 'turn-right', 'Turn right' },
    { 'flipWide', 'flip-wide', 'Mirror', now.wide }, { 'flipHigh', 'flip-high', 'Upside down', now.high },
  }) do
    local x = (at - 1) * each
    c:box(x + 2, y, each - 4, 32, 9, { fill = '#ffffff', opacity = tool[4] and 0.26 or c:hovers(tool[1]) and 0.17 or 0.1 })
    c:symbol(tool[1], x + each / 2, y + 16, 17)
    c:hit(tool[1], x + 2, y, each - 4, 32, { click = function() app.run(tool[2]) end, tip = tool[3] })
  end
  y = y + 42
  y = choice(c, y, 'aspect', 'Shape', picture.ASPECTS, now.aspect, function(value) picture.set('aspect', value) end)
  y = choice(c, y, 'crop', 'Cut to', picture.CROPS, now.crop, function(value) picture.set('crop', value) end)
  label(c, y + 13, 'Zoom')
  c:slider('zoom', 92, y + 13, INSIDE - 92 - 44, (now.zoom + 1) / 4, function(part) picture.zoom(part * 4 - 1) end, { middle = 0.25, reset = function() picture.zoom(0) end })
  c:text(INSIDE, y + 13, ('%d%%'):format(math.floor(2 ^ now.zoom * 100 + 0.5)), { size = 11, align = 6, opacity = 0.85 })
  y = y + 32
  y = switch(c, y, 'fill', 'Fill the window', now.fill, function(value) picture.set('fill', value) end)
  if app.software then
    c:text(0, y + 12, 'Drawn by the processor. Colors and less noise', { size = 10.5, opacity = 0.45 })
    c:text(0, y + 26, 'make it work harder.', { size = 10.5, opacity = 0.45 })
    y = y + 38
  end
  return y + 6
end

local function track_choice(c, y, id, text, kind, chosen, change, none)
  local list = {}
  if none then list[1] = { false, none } end
  for _, track in ipairs(subs.of(kind)) do list[#list + 1] = { track.id, subs.track_name(track) } end
  if #list == 0 then list[1] = { false, 'None' } end
  return choice(c, y, id, text, list, chosen or false, change)
end

local function selected(kind, second)
  for _, track in ipairs(subs.of(kind)) do
    if track.selected and (kind ~= 'sub' or (track['main-selection'] or 0) == (second and 1 or 0)) then return track.id end
  end
end

local function draw_sound(c)
  local y = heading(c, 0, 'Track')
  y = track_choice(c, y, 'audio', 'Sound', 'audio', selected('audio'), function(id) if id then subs.choose_sound(id) end end)
  y = choice(c, y, 'device', 'Play through', sound.devices(), prefs.device, function(value) prefs.set('device', value) end)
  y = choice(c, y, 'channels', 'Channels', { { 'stereo', 'As recorded' }, { 'mono', 'Mono' }, { 'swap', 'Left and right swapped' }, { 'left', 'Only left' }, { 'right', 'Only right' } },
    prefs.channels, function(value) prefs.set('channels', value) end)
  label(c, y + 13, 'Delay')
  c:stepper('audio-delay', 110, y, INSIDE - 110, ('%d ms'):format(math.floor((state.audio_delay or 0) * 1000 + 0.5)),
    function(by) sound.delay((state.audio_delay or 0) + by * 0.05) end, function() sound.delay(0) end)
  y = y + 34
  y = switch(c, y, 'level', 'Same loudness everywhere', prefs.level, function(value) prefs.set('level', value) end)
  y = heading(c, y + 10, 'Equalizer')
  c:switch('equalizer', INSIDE - 34, y - 16, prefs.equalizer, function(value) prefs.set('equalizer', value) end)
  y = y + 4
  local presets = {}
  for _, preset in ipairs(sound.PRESETS) do presets[#presets + 1] = { preset[1], preset[1] } end
  c:choice('preset', 0, y, INSIDE, prefs.preset, function(x, top, w) menu.show(options(presets, prefs.preset, sound.preset), x, top, w) end)
  y = y + 42
  local each = INSIDE / 10
  c:box(0, y + 50, INSIDE, 0.8, 0, { fill = '#ffffff', opacity = 0.12 })
  for at = 1, 10 do
    local x = (at - 0.5) * each
    c:fader('band' .. at, x, y, 100, prefs.bands[at] / sound.MOST, function(value) sound.band(at, value * sound.MOST) end)
    c:text(x, y + 116, sound.NAMES[at], { size = 9, align = 5, opacity = 0.5 })
  end
  y = y + 130
  if state.kind == 'music' then
    y = heading(c, y + 6, 'While music plays')
    y = choice(c, y, 'visual', 'Show', { { 'bars', 'Bars' }, { 'wave', 'Wave' }, { 'off', 'Only the cover' } }, prefs.visual, function(value) prefs.set('visual', value) end)
  end
  return y
end

local function draw_subtitles(c)
  local y = heading(c, 0, 'Track')
  y = track_choice(c, y, 'sub', 'Subtitles', 'sub', selected('sub'), function(id) subs.choose(id or nil) end, 'Off')
  if #subs.of('sub') > 1 then
    y = track_choice(c, y, 'sub2', 'Second', 'sub', selected('sub', true), function(id) subs.choose_second(id or nil) end, 'Off')
  end
  local half = (INSIDE - 8) / 2
  c:label('load', 'Load a File…', 0, y, function() app.run('load-subtitles') end, { w = half })
  c:label('search', 'Find Online…', half + 8, y, function() app.run('find-subtitles') end, { w = half })
  y = y + 38
  label(c, y + 13, 'Delay')
  c:stepper('sub-delay', 110, y, INSIDE - 110, ('%s s'):format(words.number(state.sub_delay or 0, 1)),
    function(by) subs.delay((state.sub_delay or 0) + by * 0.1) end, function() subs.delay(0) end)
  y = y + 34
  y = choice(c, y, 'encoding', 'Letters', subs.ENCODINGS, prefs.sub_encoding, function(value) prefs.set('sub_encoding', value) end)
  y = heading(c, y + 8, 'Look')
  label(c, y + 10, 'Size')
  c:slider('sub-size', 92, y + 10, INSIDE - 92 - 44, (prefs.sub_size - 40) / 210, function(part)
    local size = math.floor(part * 210 / 5 + 0.5) * 5 + 40
    prefs.set('sub_size', math.abs(size - 100) < 5 and 100 or size)
  end, { reset = function() prefs.set('sub_size', 100) end })
  c:text(INSIDE, y + 10, prefs.sub_size .. '%', { size = 11, align = 6, opacity = 0.85 })
  y = y + 28
  label(c, y + 10, 'Height')
  c:slider('sub-place', 92, y + 10, INSIDE - 92 - 44, (100 - prefs.sub_place) / 95, function(part) prefs.set('sub_place', math.floor(100 - part * 95 + 0.5)) end,
    { reset = function() prefs.set('sub_place', 100) end })
  c:text(INSIDE, y + 10, (100 - prefs.sub_place) .. '%', { size = 11, align = 6, opacity = 0.85 })
  y = y + 32
  label(c, y + 11, 'Color')
  for at, color in ipairs(subs.COLORS) do
    local x = 110 + (at - 1) * 27 + 11
    if prefs.sub_color == color then c:box(x - 12, y - 1, 24, 24, 12, { edge = '#ffffff', edge_opacity = 0.95, edge_width = 1.5 }) end
    c:box(x - 9, y + 2, 18, 18, 9, { fill = color, edge = '#000000', edge_opacity = 0.2, edge_width = 0.5 })
    c:hit('color' .. at, x - 13, y - 2, 26, 26, { click = function() prefs.set('sub_color', color) end })
  end
  y = y + 32
  label(c, y + 13, 'Behind')
  c:segments('style', 92, y, INSIDE - 92, subs.STYLES, prefs.sub_style, function(value) prefs.set('sub_style', value) end)
  y = y + 34
  y = choice(c, y, 'font', 'Font', panel.fonts(), prefs.sub_font, function(value) prefs.set('sub_font', value) end)
  y = switch(c, y, 'bold', 'Bold', prefs.sub_bold, function(value) prefs.set('sub_bold', value) end)
  y = switch(c, y, 'force', 'Also for styled subtitles', prefs.sub_force, function(value) prefs.set('sub_force', value) end)
  return y
end

local fonts
function panel.fonts()
  if fonts then return fonts end
  local list = { { '', 'As the system' } }
  local result = require('store').run({ 'fc-list', ':', 'family' })
  local seen = {}
  for line in (result and result.stdout or ''):gmatch('[^\n]+') do
    local name = line:match('^([^,]+)')
    -- Each script of Noto is a family of its own. The usual ones are enough here.
    if name and not seen[name] and not name:match('^Noto Sans %u') and not name:match('^Noto Serif %u') and not name:match('Symbols') and not name:match('Emoji')
      or name and not seen[name] and name:match('^Noto %a+ Arabic') then
      seen[name] = true
      list[#list + 1] = { name, name }
    end
  end
  table.sort(list, function(a, b) return a[1] < b[1] end)
  fonts = list
  return list
end

local ROW = 34
local function draw_list(c, h)
  local y = 0
  c:label('add', 'Add…', 0, y, function() app.run('add') end, { h = 26, size = 12 })
  c:button('shuffle', 'shuffle', INSIDE - 48, y + 13, function() app.run('shuffle') end, { size = 16, box = 28, on = state.shuffle, on_color = '#4aa3ff', tip = 'Shuffle' })
  c:button('repeat', 'again', INSIDE - 16, y + 13, function() app.run('repeat') end, { size = 16, box = 28, on = state.repeat_one or state.repeat_all, on_color = '#4aa3ff',
    tip = state.repeat_one and 'Repeats this one' or state.repeat_all and 'Repeats the list' or 'Repeat' })
  if state.repeat_one then c:text(INSIDE - 8, y + 5, '1', { size = 8, weight = 700, align = 5, color = '#4aa3ff' }) end
  y = y + 36
  for at, item in ipairs(state.playlist) do
    -- Long lists draw only what is seen.
    if y + ROW > scroll.y and y < scroll.y + h then
      local id = 'item' .. at
      local on = at == state.at
      if on or c:hovers(id) or c:hovers(id .. 'x') then c:box(-8, y, INSIDE + 16, ROW - 2, 8, { fill = on and '#0a84ff' or '#ffffff', opacity = on and 0.85 or 0.09 }) end
      if on then
        c:symbol(state.pause and 'pause' or 'play', 8, y + 16, 12)
      else
        c:text(8, y + 16, tostring(at), { size = 10.5, align = 5, opacity = 0.45 })
      end
      local near = c:hovers(id) or c:hovers(id .. 'x')
      c:text(24, y + 16, on and state.title ~= '' and state.title or item.title or words.name(item.filename), { size = 12.5, weight = on and 600 or 450, room = INSIDE - 24 - (near and 22 or 0) })
      c:hit(id, -8, y, INSIDE + 16, ROW - 2, {
        click = function() mp.commandv('playlist-play-index', at - 1) end,
        right = function(x, top)
          menu.show({
            { label = 'Play', act = function() mp.commandv('playlist-play-index', at - 1) end },
            { label = 'Play Next', disabled = at == state.at, act = function() mp.commandv('playlist-move', at - 1, state.at or 0) end },
            { line = true },
            { label = 'Move Up', disabled = at == 1, act = function() mp.commandv('playlist-move', at - 1, at - 2) end },
            { label = 'Move Down', disabled = at == #state.playlist, act = function() mp.commandv('playlist-move', at - 1, at + 1) end },
            { line = true },
            { label = 'Remove', act = function() mp.commandv('playlist-remove', at - 1) end },
            { label = 'Remove All Others', act = function() mp.commandv('playlist-clear') end },
          }, x, top)
        end,
      })
      if near then c:button(id .. 'x', 'close', INSIDE - 4, y + 16, function() mp.commandv('playlist-remove', at - 1) end, { size = 11, box = 20, weight = 2.4, opacity = 0.7 }) end
    end
    y = y + ROW
  end
  return y
end

local function draw_chapters(c)
  if #state.chapters == 0 then
    c:text(INSIDE / 2, 60, 'No chapters in this file', { size = 12.5, align = 5, opacity = 0.5 })
    return 90
  end
  local y = 0
  for at, chapter in ipairs(state.chapters) do
    local on = state.chapter == at - 1
    if on or c:hovers('chapter' .. at) then c:box(-8, y, INSIDE + 16, ROW - 2, 8, { fill = on and '#0a84ff' or '#ffffff', opacity = on and 0.85 or 0.09 }) end
    c:text(4, y + 16, chapter.title and chapter.title ~= '' and chapter.title or 'Chapter ' .. at, { size = 12.5, weight = on and 600 or 450, room = INSIDE - 70 })
    c:text(INSIDE - 4, y + 16, words.clock(chapter.time), { size = 11, align = 6, opacity = 0.65 })
    c:hit('chapter' .. at, -8, y, INSIDE + 16, ROW - 2, { click = function() engine.set('chapter', at - 1) end })
    y = y + ROW
  end
  return y
end

--- Name and value of what is known about the file.
function panel.facts()
  local get, list = mp.get_property_native, {}
  local function add(name, value) if value and value ~= '' then list[#list + 1] = { name, value } end end
  local tags = {}
  for key, value in pairs(state.metadata or {}) do tags[key:lower()] = value end
  add('Title', state.title)
  add('Artist', tags.artist)
  add('Album', tags.album)
  add('Year', tags.date)
  add(false, true)
  add(state.network and 'Address' or 'Folder', state.path and (state.network and state.path or places.parent(state.path):gsub('^' .. require('store').home:gsub('%p', '%%%0'), '~')))
  local size = get('file-size')
  add('Size', size and words.bytes(size))
  add('Length', state.duration > 0 and words.clock(state.duration))
  add('Kind', get('file-format'))
  local video = get('video-dec-params')
  if video and state.kind ~= 'music' then
    add(false, true)
    add('Picture', ('%d × %d'):format(video.w or 0, video.h or 0))
    add('Coded as', get('video-format'))
    local rate = get('container-fps')
    add('Pictures', rate and rate > 0 and words.number(rate, 3) .. ' per second')
    local bits = get('video-bitrate')
    add('Data', bits and bits > 0 and ('%.1f Mbit/s'):format(bits / 1e6))
    add('Colors', video.gamma == 'pq' and 'HDR (PQ)' or video.gamma == 'hlg' and 'HDR (HLG)' or video.colormatrix)
    local decoder = get('hwdec-current')
    add('Decoded by', decoder and decoder ~= 'no' and decoder ~= '' and 'Graphics card (' .. decoder .. ')' or 'Processor')
    add('Left out', ('%d pictures'):format((get('frame-drop-count') or 0) + (get('decoder-frame-drop-count') or 0)))
  end
  local heard = get('audio-params')
  if heard then
    add(false, true)
    add('Sound', get('audio-codec-name'))
    add('Channels', heard['hr-channels'] or heard.channels)
    add('Samples', heard.samplerate and words.number(heard.samplerate / 1000, 1) .. ' kHz')
    local bits = get('audio-bitrate')
    add('Data', bits and bits > 0 and ('%d kbit/s'):format(bits / 1000))
  end
  return list
end

local function draw_info(c)
  local y = 0
  for _, fact in ipairs(panel.facts()) do
    if not fact[1] then
      c:box(0, y + 5, INSIDE, 0.8, 0, { fill = '#ffffff', opacity = 0.12 })
      y = y + 12
    else
      c:text(74, y + 10, fact[1], { size = 11.5, align = 6, opacity = 0.5 })
      c:text(84, y + 10, tostring(fact[2]), { size = 12, room = INSIDE - 84 })
      y = y + 21
    end
  end
  return y
end

local DRAW = { picture = draw_picture, sound = draw_sound, subtitles = draw_subtitles, list = draw_list, chapters = draw_chapters, info = draw_info }

--- Where the pane is: x, y, width, height. It is as high as its content, or as there is room.
local heights = {}
function panel.place()
  local below = ui.w < 860 and 122 or 18
  return ui.w - W - 12, 44, W, math.min(math.max(140, ui.h - 44 - below), (heights[panel.pane] or 9999) + 70)
end

ui.layer('panel', { z = 30, fade = 0.16, on_close = function() ui.dirty('bar') end, draw = function(c, layer)
  local x, y, w, h = panel.place()
  -- It slides in a little.
  c.dx = (1 - layer.amount) * 14
  c:glass(x, y, w, h, 18, { opacity = 0.9 })
  c:hit('pane', x, y, w, h, {})
  c:segments('tab', x + PAD, y + 14, w - 2 * PAD, TABS[GROUP[panel.pane]], panel.pane, function(pane)
    panel.pane, scroll.y, last[GROUP[pane]] = pane, 0, pane
    ui.dirty('panel')
  end)
  local top = y + 54
  c:scroll('scroll', x + PAD - 10, top, w - 2 * PAD + 20, h - 54 - 12, scroll, function(inside)
    inside.dx = inside.dx + x + PAD
    local high = DRAW[panel.pane](inside, h - 66)
    inside.dx = inside.dx - x - PAD
    if heights[panel.pane] ~= high then
      heights[panel.pane] = high
      ui.dirty('panel')
    end
    return high
  end)
end })

return panel
