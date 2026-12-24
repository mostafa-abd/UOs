--- The player of Universal OS. mpv plays, and what is here draws the window and answers keys and clicks.
local here = mp.get_script_directory()
package.path = table.concat({ here .. '/?.lua', here .. '/lib/?.lua', here .. '/parts/?.lua', here .. '/views/?.lua', package.path }, ';')

local store = require 'store'
store.prepare()

local app = require 'app'
local ui = require 'ui'
local engine = require 'engine'
local prefs = require 'prefs'
local sound = require 'sound'
local picture = require 'picture'
local subs = require 'subs'
local stage = require 'stage'
local window = require 'window'
local share = require 'share'

local state = app.state
state.window = mp.get_property_native('force-window') ~= 'no' and mp.get_property_native('force-window') ~= false

-- The layers of the picture --------------------------------------------------

local overlays = {}
ui.host.show = function(layer, text)
  local overlay = overlays[layer.name]
  if not text or text == '' then
    if overlay then overlay:remove() end
    return
  end
  if not overlay then
    overlay = mp.create_osd_overlay('ass-events')
    overlay.z = layer.z
    overlays[layer.name] = overlay
  end
  overlay.res_x, overlay.res_y, overlay.data = ui.pw, ui.ph, text
  overlay:update()
end
ui.host.after = function(seconds, run) mp.add_timeout(seconds, run) end
ui.host.time = mp.get_time
ui.host.move_window = function()
  if not state.full then mp.command('begin-vo-dragging') end
end

local toast = require 'toast'
app.say = function(text, options) if state.window then toast.say(text, options) end end
app.seek, app.set_volume, app.look_at_time = engine.seek, sound.volume, engine.look

require 'actions'
local bar = require 'bar'
local menu = require 'menu'
local panel = require 'panel'
local sheet = require 'sheet'
local hover = require 'hover'
local now = require 'now'
require 'home'
local input = require 'input'

app.panel_is, app.panel_group = panel.is, panel.group
app.is_busy = function() return ui.is_open('menu') or ui.is_open('sheet') end
--- Subtitles make room for the pane.
local function lift()
  local _, top = bar.place()
  if bar.is_small() then _, top = bar.line() end
  subs.lift(ui.is_open('bar') and state.kind == 'video' and math.floor(100 * (top - 6) / ui.h) or 100)
end
app.on_bar = function(open)
  engine.set('cursor-autohide', open and 'no' or 1)
  lift()
end
window.close_panes = function()
  for _, name in ipairs({ 'menu', 'sheet', 'panel' }) do ui.close(name) end
end

-- What needs a window ---------------------------------------------------------

local function add(id, name, group, keys, run) app.action({ id = id, name = name, group = group, keys = keys, run = run }) end
add('open', 'Open a file', 'Files', { 'Ctrl+o', 'o' }, function() sheet.open() end)
add('add', 'Add to the list', 'Files', {}, function() sheet.open({ add = true }) end)
add('open-address', 'Open an address', 'Files', { 'Ctrl+u' }, function() sheet.address() end)
add('load-subtitles', 'Load subtitles', 'Subtitles', { 'Ctrl+t' }, function() if not state.idle then sheet.open({ subtitles = true }) end end)
add('find-subtitles', 'Find subtitles online', 'Subtitles', {}, function()
  -- The page needs no account. What it gives is dropped here or opened from Downloads.
  local words = subs.search_words():gsub('[^%w%-_ \128-\255]', ''):gsub('[^%w]', function(letter) return ('%%%02X'):format(letter:byte()) end)
  store.start({ 'xdg-open', 'https://www.opensubtitles.org/en/search2/sublanguageid-all/moviename-' .. words })
  app.say('Opening OpenSubtitles.org. Drop the file here afterwards.', { symbol = 'web', seconds = 5 })
end)
add('panel-list', 'Playlist', 'Panes', { 'Ctrl+l' }, function() panel.toggle('list') end)
add('panel-chapters', 'Chapters', 'Panes', { 'Ctrl+k' }, function() panel.toggle('chapters') end)
add('panel-info', 'About this file', 'Panes', { 'Ctrl+i' }, function() panel.toggle('info') end)
add('panel-picture', 'Picture', 'Panes', { 'Ctrl+1' }, function() panel.toggle('picture') end)
add('panel-sound', 'Sound', 'Panes', { 'Ctrl+2' }, function() panel.toggle('sound') end)
add('panel-subtitles', 'Subtitles', 'Panes', { 'Ctrl+3' }, function() panel.toggle('subtitles') end)
add('settings', 'Settings', 'Panes', { 'Ctrl+,' }, function() sheet.settings() end)
add('keys', 'Keys', 'Panes', { 'F1' }, function() sheet.settings('keys') end)

local function item(id, label, more)
  local entry = { label = label or app.find(id).name, keys = input.first(id), act = function() app.run(id) end }
  for key, value in pairs(more or {}) do entry[key] = value end
  return entry
end

local function tracks(kind, choose, none)
  local list = {}
  for _, track in ipairs(subs.of(kind)) do
    list[#list + 1] = { label = subs.track_name(track), on = track.selected and (track['main-selection'] or 0) == 0 or false, act = function() choose(track.id) end }
  end
  if none then
    local any = false
    for _, entry in ipairs(list) do any = any or entry.on end
    table.insert(list, 1, { label = none, on = not any, act = function() choose(nil) end })
  end
  return list
end

local function speeds()
  local list = {}
  for _, value in ipairs({ 0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 3, 4 }) do
    list[#list + 1] = { label = value == 1 and 'Normal' or value .. '×', on = math.abs(state.speed - value) < 0.01, act = function() engine.speed(value) end }
  end
  return list
end

local function choices(list, name)
  local items = {}
  for _, entry in ipairs(list) do
    items[#items + 1] = { label = entry[2], on = picture.now[name] == entry[1], act = function() picture.set(name, entry[1]) end }
  end
  return items
end

local function context(x, y)
  if state.idle then
    return menu.show({ item('open', 'Open a File…'), item('open-address', 'Open an Address…'), { line = true }, item('settings', 'Settings…'), item('keys', 'Keys…'), { line = true }, item('close') }, x, y)
  end
  local film = state.kind ~= 'music'
  local sounds = tracks('audio', subs.choose_sound)
  local texts = tracks('sub', subs.choose, 'Off')
  texts[#texts + 1] = { line = true }
  texts[#texts + 1] = item('load-subtitles', 'Load a File…')
  texts[#texts + 1] = item('find-subtitles', 'Find Online…')
  texts[#texts + 1] = item('panel-subtitles', 'Look and Delay…')
  sounds[#sounds + 1] = { line = true }
  sounds[#sounds + 1] = item('mute', state.mute and 'Sound On' or 'Sound Off')
  sounds[#sounds + 1] = item('panel-sound', 'Equalizer and More…')
  local list = {
    item('play-pause', state.pause and 'Play' or 'Pause'),
    { label = 'Speed', items = speeds() },
    { label = 'Repeat', items = {
      { label = 'Off', on = not state.repeat_one and not state.repeat_all, act = function() engine.set('loop-file', 'no') engine.set('loop-playlist', 'no') end },
      { label = 'This One', on = state.repeat_one or false, act = function() engine.set('loop-file', 'inf') end },
      { label = 'The List', on = state.repeat_all or false, act = function() engine.set('loop-file', 'no') engine.set('loop-playlist', 'inf') end },
      { line = true },
      item('part', not state.a and 'Part: Start Here' or not state.b and 'Part: End Here' or 'Part: Off'),
    } },
    { line = true },
    { label = 'Sound', items = sounds },
  }
  local function put(entry) list[#list + 1] = entry end
  if film then
    put({ label = 'Subtitles', items = texts })
    put({ label = 'Picture', items = {
      { label = 'Shape', items = choices(picture.ASPECTS, 'aspect') }, { label = 'Cut to', items = choices(picture.CROPS, 'crop') },
      item('fill', 'Fill the Window', { on = picture.now.fill }), { line = true },
      item('turn-left', 'Turn Left'), item('turn-right', 'Turn Right'), item('flip-wide', 'Mirror', { on = picture.now.wide }), item('flip-high', 'Upside Down', { on = picture.now.high }),
      { line = true }, item('panel-picture', 'Colors and More…'),
    } })
  end
  if #state.chapters > 1 then put(item('panel-chapters', 'Chapters…')) end
  put({ line = true })
  put({ label = 'Window', items = {
    item('fullscreen', state.full and 'Leave Full Screen' or 'Full Screen'), item('mini', state.mini and 'Large Window' or 'Small Window on Top'),
    item('on-top', 'Always on Top', { on = state.on_top or false }), { line = true }, item('size-half', '50%'), item('size-full', '100%'), item('size-double', '200%'),
  } })
  if film then put(item('save-picture', 'Save This Picture')) end
  put(item('record', state.a and state.b and 'Save the Chosen Part' or state.recording and 'End and Save the Part' or 'Save a Part from Here'))
  put({ line = true })
  put(item('open', 'Open a File…'))
  put(item('open-address', 'Open an Address…'))
  put(item('panel-list', 'Playlist'))
  put(item('panel-info', 'About This File'))
  put(item('settings', 'Settings…'))
  menu.show(list, x, y)
end

-- Keys and the pointer --------------------------------------------------------

--- Escape closes what is on top, and leaves full screen at last.
table.insert(input.takers, 1, function(name)
  if ui.is_open('menu') then
    if name:find('^Ctrl%+') then
      menu.close()
      return false
    end
    menu.key(name == 'KP_ENTER' and 'ENTER' or name)
    return true
  end
  if name ~= 'ESC' then return ui.is_open('sheet') end
  if ui.is_open('sheet') then sheet.close()
  elseif ui.is_open('panel') then ui.close('panel')
  elseif state.full then engine.set('fullscreen', false)
  elseif state.mini then window.mini() end
  return true
end)

input.bind()
input.pointer({
  moved = function(inside)
    if inside then bar.wake() else bar.leave() end
    hover.look()
  end,
  click = function() if prefs.click_pauses and not state.idle and state.kind ~= 'music' then engine.toggle() end end,
  double = function() if not state.idle then app.run(state.mini and 'mini' or 'fullscreen') end end,
  right = function(x, y)
    local over = ui.find(x, y)
    if over and over.on.right then return over.on.right(x, y) end
    if not over or over.layer.name == 'bar' or over.layer.name == 'time' or over.layer.name == 'now' then context(x, y) end
  end,
  wheel = function(steps) if not state.idle then sound.volume(state.volume + steps * 5) end end,
  sideways = function(steps) engine.step(steps * 5) end,
})

-- What changes ----------------------------------------------------------------

local function measure()
  local size = mp.get_property_native('osd-dimensions')
  if not size or size.w < 1 then return end
  local unit = math.max(1, mp.get_property_number('display-hidpi-scale') or 1)
  state.room = { x = size.ml / unit, y = size.mt / unit, w = (size.w - size.ml - size.mr) / unit, h = (size.h - size.mt - size.mb) / unit }
  ui.resize(size.w, size.h, unit)
  lift()
  ui.dirty()
end
mp.observe_property('osd-dimensions', 'native', measure)
mp.observe_property('display-hidpi-scale', 'native', measure)

--- While the controls are seen, the time moves. Else nothing wakes the processor.
local ticks = mp.add_periodic_timer(0.2, function()
  if not state.idle and not ui.held then
    engine.look()
    ui.dirty('time')
  end
  if ui.is_open('now') then now.follow() end
  bar.rest()
end)
ticks:kill()

local function look()
  local shown = state.window and not state.minimized
  local music = state.kind == 'music' and not state.idle
  ui.set('home', state.idle)
  ui.set('now', music)
  if state.idle or music then bar.wake() end
  if shown and (music or ui.is_open('bar') and not state.idle) then ticks:resume() else ticks:kill() end
end

local on_bar = app.on_bar
app.on_bar = function(open)
  on_bar(open)
  look()
end

engine.follow()
app.watch({ 'idle', 'loaded', 'minimized', 'shown' }, look)
app.watch({ 'kind', 'loaded', 'mini' }, lift)
mp.observe_property('current-vo', 'string', function(_, name)
  if name ~= 'wlshm' or app.software then return end
  -- The graphics card did not work, so the processor does everything.
  app.software = true
  picture.renew()
end)
app.watch({ 'pause', 'mute', 'volume', 'playlist', 'full', 'mini', 'title', 'a', 'b', 'chapters', 'shuffle', 'repeat_one', 'repeat_all' }, function()
  ui.dirty('bar')
  ui.dirty('time')
  ui.dirty('now')
end)
app.watch({ 'playlist', 'at', 'chapters', 'chapter', 'tracks', 'pause', 'sub_delay', 'audio_delay', 'look', 'shuffle', 'repeat_one', 'repeat_all', 'loaded', 'title' }, function()
  if ui.is_open('panel') then ui.dirty('panel') end
end)
app.watch({ 'focused' }, function(value)
  ui.focused = value
  ui.dirty('bar')
end)
app.watch({ 'pause', 'loaded', 'full', 'mini' }, function() if state.window and not state.idle then bar.wake() end end)
app.watch({ 'waiting' }, function(value)
  if value and not state.idle then app.say('Loading…', { symbol = 'download', seconds = 60 }) else ui.close('toast') end
end)
app.watch({ 'kind' }, function(kind)
  if kind ~= 'music' then state.window = true end
  -- Only a film keeps the screen on.
  engine.set('stop-screensaver', kind == 'video')
  engine.set('autofit', kind == 'music' and ('%dx%d'):format(stage.W, stage.H) or '')
end)
app.watch({ 'minimized' }, function(value)
  if value and prefs.pause_in_back and state.kind == 'video' then engine.set('pause', true) end
end)
prefs.on_change(function(name)
  if name == 'visual' then stage.renew() end
  if name == 'click_pauses' then return end
  ui.dirty()
end)

local first = true
mp.register_event('file-loaded', function()
  if first and prefs.start_full and state.kind == 'video' then engine.set('fullscreen', true) end
  first = false
end)

mp.register_event('shutdown', function() prefs.flush() end)

sound.start()
picture.start()
subs.start()
share.start()
look()
