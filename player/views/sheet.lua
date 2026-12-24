--- Windows inside the window: open a file, open an address, settings and keys.
local app = require 'app'
local draw = require 'draw'
local engine = require 'engine'
local field = require 'field'
local history = require 'history'
local input = require 'input'
local menu = require 'menu'
local places = require 'places'
local prefs = require 'prefs'
local store = require 'store'
local subs = require 'subs'
local ui = require 'ui'
local widgets = require 'widgets'
local words = require 'words'

local sheet = {}
local shown
local scroll = { y = 0 }

function sheet.close()
  field.focus(nil)
  ui.close('sheet')
end

local function show(what)
  shown, scroll = what, { y = 0 }
  ui.open('sheet')
  ui.dirty('sheet')
end

local function frame(w, h)
  w, h = math.min(w, ui.w - 24), math.min(h, ui.h - 56)
  return (ui.w - w) / 2, math.max(40, (ui.h - h) / 2), w, h
end

-- Opening files --------------------------------------------------------------

local browse = { path = nil, list = {}, chosen = {}, last = nil, find = nil }

local function wanted(name)
  if browse.for_subtitles then return subs.EXTENSIONS[places.end_of(name)] and 'subtitles' or nil end
  return places.kind(name)
end

local function visible()
  local text = browse.find.text:lower()
  if text == '' then return browse.list end
  local list = {}
  for _, item in ipairs(browse.list) do
    if item.name:lower():find(text, 1, true) then list[#list + 1] = item end
  end
  return list
end

local function go(path)
  browse.path, browse.chosen, browse.last = path, {}, nil
  browse.list = places.read(path, wanted)
  browse.find.text, browse.find.caret = '', 0
  scroll.y = 0
  ui.dirty('sheet')
end

local function chosen()
  local list = {}
  for _, item in ipairs(visible()) do
    if browse.chosen[item.path] then list[#list + 1] = item end
  end
  return list
end

local function accept()
  local list = chosen()
  if #list == 1 and list[1].folder then return go(list[1].path) end
  if #list == 0 then
    if browse.for_subtitles then return end
    list = { { path = browse.path } }
  end
  sheet.close()
  if browse.for_subtitles then
    for _, item in ipairs(list) do subs.add(item.path) end
    return
  end
  local paths = {}
  for at, item in ipairs(list) do paths[at] = item.path end
  engine.open(paths, { add = browse.add })
end

--- With Ctrl one more, with Shift all between.
local function pick(item)
  if ui.with == 'ctrl' then
    browse.chosen[item.path] = not browse.chosen[item.path] or nil
  elseif ui.with == 'shift' and browse.last then
    local inside = false
    for _, other in ipairs(visible()) do
      local edge = other.path == item.path or other.path == browse.last
      if edge or inside then browse.chosen[other.path] = true end
      if edge and item.path ~= browse.last then inside = not inside end
    end
  else
    browse.chosen = { [item.path] = true }
  end
  browse.last = item.path
  ui.dirty('sheet')
end

local function move(by)
  local list, at = visible(), 0
  for index, item in ipairs(list) do
    if item.path == browse.last then at = index end
  end
  local item = list[widgets.clamp(at + by, 1, #list)]
  if item then
    pick(item)
    local top = (widgets.clamp(at + by, 1, #list) - 1) * 28
    scroll.y = widgets.clamp(scroll.y, top - (browse.high or 280) + 56, top)
    if scroll.y < 0 then scroll.y = 0 end
  end
end

--- options: { add = to the list, subtitles }
function sheet.open(options)
  options = options or {}
  browse.for_subtitles, browse.add = options.subtitles, options.add
  browse.find = { text = '', caret = 0, hint = 'Search', enter = accept, changed = function() scroll.y, browse.chosen = 0, {} end,
    other = function(name)
      if name == 'DOWN' then move(1) elseif name == 'UP' then move(-1) else return false end
      return true
    end }
  local path = app.state.path
  local start = browse.path
  if options.subtitles and path and not app.state.network then start = places.parent(path) end
  if not start then
    local list = places.list()
    start = list[1] and list[1].path or store.home
  end
  go(start)
  show('open')
  field.focus(browse.find)
end

local SYMBOLS = { video = 'film', sound = 'note', list = 'list', subtitles = 'subtitles' }

local clicked, clicked_at
local function click(item)
  -- The second click opens.
  if clicked == item.path and mp.get_time() - clicked_at < 0.4 then
    browse.chosen = { [item.path] = true }
    clicked = nil
    return accept()
  end
  clicked, clicked_at = item.path, mp.get_time()
  pick(item)
end

local function draw_open(c)
  local x, y, w, h = frame(680, 460)
  c:glass(x, y, w, h, 16, { opacity = 0.96 })
  c:hit('pane', x, y, w, h, {})
  local side = w > 520 and 158 or 0
  if side > 0 then
    c:box(x + side, y + 1, 1, h - 2, 0, { fill = '#ffffff', opacity = 0.09 })
    c:text(x + 18, y + 25, browse.for_subtitles and 'Subtitles' or 'Open', { size = 14, weight = 680 })
    for at, place in ipairs(places.list()) do
      local top = y + 46 + (at - 1) * 30
      if top + 30 > y + h - 50 then break end
      local on = browse.path == place.path
      if on or c:hovers('place' .. at) then c:box(x + 8, top, side - 16, 28, 7, { fill = '#ffffff', opacity = on and 0.15 or 0.07 }) end
      c:symbol(place.symbol, x + 24, top + 14, 15, { color = '#5fb0ff' })
      c:text(x + 40, top + 14, place.name, { size = 12.5, room = side - 56 })
      c:hit('place' .. at, x + 8, top, side - 16, 28, { click = function() go(place.path) end })
    end
  end
  local left, inner = x + side + 14, w - side - 28
  c:button('up', 'back', left + 12, y + 25, function() go(places.parent(browse.path)) end, { size = 15, box = 28, disabled = browse.path == '/', tip = 'The folder above' })
  c:text(left + 34, y + 25, browse.path == store.home and 'Home' or words.name(browse.path, true), { size = 13.5, weight = 620, room = inner - 34 - 168 })
  c:field('find', left + inner - 160, y + 11, 160, browse.find, { h = 28, symbol = 'search' })
  local top, list = y + 50, visible()
  browse.high = h - 50 - 56
  c:scroll('files', left - 6, top, inner + 12, browse.high, scroll, function(inside)
    if #list == 0 then
      inside:text(left + inner / 2, 70, browse.find.text ~= '' and 'Nothing found' or browse.for_subtitles and 'No subtitles in this folder' or 'Nothing to play in this folder', { size = 13, align = 5, opacity = 0.5 })
      return 100
    end
    for at, item in ipairs(list) do
      local line = (at - 1) * 28
      if line + 28 > scroll.y and line < scroll.y + browse.high then
        local id, on = 'file' .. at, browse.chosen[item.path]
        if on or inside:hovers(id) then inside:box(left - 4, line, inner + 2, 27, 7, { fill = on and widgets.ACCENT or '#ffffff', opacity = on and 0.9 or 0.07 }) end
        inside:symbol(item.folder and 'folder' or SYMBOLS[item.kind], left + 12, line + 13.5, 15, { color = on and '#ffffff' or item.folder and '#5fb0ff' or '#d0d0d6' })
        inside:text(left + 28, line + 13.5, item.name, { size = 12.5, room = inner - 50 })
        if item.folder then inside:symbol('chevron', left + inner - 14, line + 13.5, 11, { opacity = 0.45, weight = 2.2 }) end
        inside:hit(id, left - 4, line, inner + 2, 28, { click = function() click(item) end })
      end
    end
    return #list * 28
  end)
  local bottom = y + h - 42
  c:box(x + side + 1, bottom - 9, w - side - 2, 1, 0, { fill = '#ffffff', opacity = 0.09 })
  local count = #chosen()
  local folder_only = count == 1 and chosen()[1].folder
  local name = browse.for_subtitles and 'Load' or browse.add and 'Add' or count == 0 and 'Play Folder' or folder_only and 'Show' or 'Open'
  local wide = draw.width(name, 12.5) + 34
  local right = x + w - 14
  c:label('accept', name, right - wide, bottom, accept, { main = true, w = wide, disabled = browse.for_subtitles and count == 0 or #browse.list == 0 and count == 0 })
  c:label('cancel', 'Cancel', right - wide - 86, bottom, sheet.close, { w = 78 })
  if not browse.for_subtitles then
    c:label('address', 'Address…', left, bottom, function() sheet.address(browse.add) end, { w = 86 })
  end
end

-- An address -----------------------------------------------------------------

local address = { text = '', caret = 0 }

local function open_address()
  local text = address.text:gsub('^%s+', ''):gsub('%s+$', '')
  if text == '' then return end
  if not text:match('^%a[%w+.-]*://') then text = (text:match('^/') and 'file://' or 'https://') .. text end
  sheet.close()
  engine.open({ text }, { add = address.add })
  app.say('Opening ' .. words.name(text, true), { symbol = 'web', seconds = 3 })
end

function sheet.address(add)
  address = { text = '', caret = 0, hint = 'https://', enter = open_address, add = add }
  -- An address that was copied is probably the one.
  local copied = mp.get_property('clipboard/text') or ''
  if copied:match('^%a[%w+.-]*://%S+$') and #copied < 2000 then address.text = copied end
  address.caret = #address.text
  show('address')
  field.focus(address)
end

local helper = require 'helper'

local function draw_address(c)
  local x, y, w, h = frame(480, 218)
  c:glass(x, y, w, h, 16, { opacity = 0.96 })
  c:hit('pane', x, y, w, h, {})
  c:text(x + 22, y + 30, 'Open an Address', { size = 15, weight = 680 })
  c:text(x + 22, y + 53, 'A film, a song, a station or a playlist on the network.', { size = 12, opacity = 0.6, room = w - 44 })
  c:field('address', x + 22, y + 72, w - 44, address, { h = 34, symbol = 'web' })
  local status = helper.status()
  c:text(x + 22, y + 128, status.text, { size = 11.5, opacity = 0.6, room = w - 44 - (status.act and 116 or 0) })
  if status.act then c:label('helper', status.button, x + w - 22 - 104, y + 115, status.act, { w = 104, h = 26, size = 12, disabled = status.busy }) end
  c:label('cancel', 'Cancel', x + w - 22 - 176, y + h - 46, sheet.close, { w = 82 })
  c:label('accept', 'Open', x + w - 22 - 86, y + h - 46, open_address, { main = true, w = 86, disabled = address.text == '' })
end

-- Settings -------------------------------------------------------------------

local tab = 'general'
local recording

local function row(c, x, y, w, name, note)
  c:text(x, y + (note and 9 or 14), name, { size = 13, room = w - 190 })
  if note then c:text(x, y + 25, note, { size = 11, opacity = 0.5, room = w - 90 }) end
  return y + (note and 44 or 36)
end

local function switch(c, x, y, w, name, key, note)
  local next = row(c, x, y, w, name, note)
  c:switch(key, x + w - 34, y + (note and 16 or 14), prefs[key], function(value) prefs.set(key, value) end)
  return next
end

local function choice(c, x, y, w, name, key, list, note)
  local next = row(c, x, y, w, name, note)
  local current
  for _, item in ipairs(list) do
    if item[1] == prefs[key] then current = item[2] end
  end
  c:choice(key, x + w - 176, y + (note and 4 or 1), 176, current or '', function(left, top, wide)
    local items = {}
    for _, item in ipairs(list) do items[#items + 1] = { label = item[2], on = item[1] == prefs[key], act = function() prefs.set(key, item[1]) end } end
    menu.show(items, left, top, wide)
  end)
  return next
end

local function line(c, x, y, w)
  c:box(x, y + 3, w, 1, 0, { fill = '#ffffff', opacity = 0.09 })
  return y + 12
end

local function draw_general(c, x, w)
  local y = 0
  y = switch(c, x, y, w, 'Go on where a film was left', 'resume')
  y = switch(c, x, y, w, 'Play the next file of the folder', 'next_file')
  y = switch(c, x, y, w, 'Open films in full screen', 'start_full')
  y = switch(c, x, y, w, 'A click on the picture pauses', 'click_pauses')
  y = switch(c, x, y, w, 'Pause when minimized', 'pause_in_back')
  y = line(c, x, y, w)
  y = switch(c, x, y, w, 'Small pictures above the time line', 'thumbs', 'Only for files on this computer, and only when they are quick.')
  y = switch(c, x, y, w, 'Decode with the graphics card', 'hardware', app.software and 'This computer draws without one, so the processor does it.' or 'Saves power. Turn it off when the picture is wrong.')
  y = choice(c, x, y, w, 'Saved pictures', 'picture_format', { { 'png', 'PNG' }, { 'jpg', 'JPEG' }, { 'webp', 'WebP' } })
  y = line(c, x, y, w)
  local status = helper.status()
  local next = row(c, x, y, w, 'Films on web pages', status.text)
  if status.act then c:label('helper', status.button, x + w - 104, y + 3, status.act, { w = 104, h = 26, size = 12, disabled = status.busy }) end
  y = next
  local count = #history.all()
  next = row(c, x, y, w, 'Recent files', count == 0 and 'Nothing is remembered' or count .. ' files and where you left them')
  c:label('clear', 'Clear', x + w - 104, y + 3, function()
    history.clear()
    ui.dirty()
  end, { w = 104, h = 26, size = 12, disabled = count == 0 })
  return next
end

local function draw_keys(c, x, w)
  local y, group = 0, nil
  for _, action in ipairs(app.actions()) do
    if action.group ~= group then
      group = action.group
      c:text(x, y + 14, group, { size = 11, weight = 650, opacity = 0.55 })
      y = y + 28
    end
    local id = 'key:' .. action.id
    if y + 32 > scroll.y and y < scroll.y + 420 then
      if c:hovers(id) then c:box(x - 8, y, w + 16, 30, 7, { fill = '#ffffff', opacity = 0.06 }) end
      c:text(x, y + 15, action.name, { size = 12.5, room = w - 220 })
      local right = x + w
      if recording == action.id then
        c:box(right - 150, y + 3, 150, 24, 7, { fill = widgets.ACCENT, opacity = 0.3, edge = widgets.ACCENT })
        c:text(right - 75, y + 15, 'Press a key…', { size = 11.5, align = 5 })
      else
        local list = app.keys(action.id)
        for at = #list, 1, -1 do
          local text = input.label(list[at])
          local wide = math.max(24, draw.width(text, 11.5) + 14)
          c:box(right - wide, y + 4, wide, 22, 6, { fill = '#ffffff', opacity = 0.13 })
          c:text(right - wide / 2, y + 15, text, { size = 11.5, weight = 550, align = 5 })
          right = right - wide - 6
        end
        if #list == 0 then c:text(right, y + 15, 'No key', { size = 11.5, align = 6, opacity = 0.35 }) end
      end
      c:hit(id, x - 8, y, w + 16, 30, { click = function()
        recording = recording ~= action.id and action.id or nil
        ui.dirty('sheet')
      end })
    end
    y = y + 32
  end
  return y
end

--- While a key is chosen, all keys come here. Delete takes the keys away.
table.insert(input.takers, function(name)
  if not recording or not ui.is_open('sheet') then return false end
  local id = recording
  recording = nil
  if name == 'DEL' then
    input.set_keys(id, {})
  elseif name ~= 'ESC' and name ~= '' then
    local other = input.owner(name)
    input.set_keys(id, { name })
    if other and other.id ~= id then app.say('“' .. other.name .. '” no longer has this key', { symbol = 'keys', seconds = 3 }) end
  end
  ui.dirty('sheet')
  return true
end)

function sheet.settings(pane)
  tab, recording = pane or 'general', nil
  show('settings')
end

local function draw_settings(c)
  local x, y, w, h = frame(560, 500)
  c:glass(x, y, w, h, 16, { opacity = 0.96 })
  c:hit('pane', x, y, w, h, {})
  c:segments('tab', x + w / 2 - 120, y + 16, 240, { { 'general', 'General' }, { 'keys', 'Keys' } }, tab, function(value)
    tab, recording, scroll.y = value, nil, 0
    ui.dirty('sheet')
  end, { h = 28 })
  c:button('close', 'close', x + w - 26, y + 30, sheet.close, { size = 13, box = 28, weight = 2.2 })
  local keys = tab == 'keys'
  local high = h - 62 - (keys and 54 or 14)
  c:scroll('scroll', x + 14, y + 62, w - 20, high, scroll, function(inside) return (keys and draw_keys or draw_general)(inside, x + 30, w - 60) end)
  if keys then
    c:text(x + 30, y + h - 28, 'Click a line, then press a key. Delete takes its keys away.', { size = 11, opacity = 0.5, room = w - 180 })
    c:label('usual', 'Usual Keys', x + w - 30 - 100, y + h - 42, function()
      input.reset_keys()
      ui.dirty('sheet')
    end, { w = 100, h = 28, size = 12 })
  end
end

local DRAW = { open = draw_open, address = draw_address, settings = draw_settings }

ui.layer('sheet', { z = 40, fade = 0.14, modal = true, on_close = function() field.focus(nil) end, draw = function(c)
  c:box(0, 0, ui.w, ui.h, 0, { fill = '#000000', opacity = 0.3 })
  DRAW[shown](c)
end })

return sheet
