--- Everything the player can do, with its name and its usual keys. Keys, menus and the shell use this list.
local app = require 'app'
local engine = require 'engine'
local keep = require 'keep'
local picture = require 'picture'
local prefs = require 'prefs'
local sound = require 'sound'
local subs = require 'subs'
local window = require 'window'

local state = app.state
local group

local function add(id, name, keys, run, repeats)
  app.action({ id = id, name = name, group = group, keys = keys, run = run, repeats = repeats })
end

local function step(seconds) return function() engine.step(seconds) end end

group = 'Playing'
add('play-pause', 'Play or pause', { 'SPACE', 'k' }, engine.toggle)
add('play', 'Play', {}, function() if state.pause then engine.toggle() end end)
add('pause', 'Pause', {}, function() engine.set('pause', true) end)
add('stop', 'Stop', {}, function()
  mp.command('stop')
  if not state.window then mp.command('quit') end
end)
add('back-5', 'Back 5 seconds', { 'LEFT' }, step(-5), true)
add('ahead-5', 'Forward 5 seconds', { 'RIGHT' }, step(5), true)
add('back-10', 'Back 10 seconds', { 'Shift+LEFT', 'j' }, step(-10), true)
add('ahead-10', 'Forward 10 seconds', { 'Shift+RIGHT' }, step(10), true)
add('back-60', 'Back 1 minute', { 'Ctrl+LEFT' }, step(-60), true)
add('ahead-60', 'Forward 1 minute', { 'Ctrl+RIGHT' }, step(60), true)
add('frame-back', 'One picture back', { ',' }, function() mp.commandv('frame-back-step') end, true)
add('frame-ahead', 'One picture forward', { '.' }, function() mp.commandv('frame-step') end, true)
add('start', 'To the start', { 'HOME' }, function() engine.seek(0) end)
add('previous', 'Previous', { 'p', 'PGUP' }, function() engine.other(-1) end)
add('next', 'Next', { 'n', 'PGDWN' }, function() engine.other(1) end)
add('chapter-back', 'Previous chapter', { 'Ctrl+PGUP' }, function() if #state.chapters > 0 then mp.commandv('add', 'chapter', -1) end end)
add('chapter-ahead', 'Next chapter', { 'Ctrl+PGDWN' }, function() if #state.chapters > 0 then mp.commandv('add', 'chapter', 1) end end)
add('slower', 'Slower', { '[' }, function() engine.speed(state.speed - 0.1) end, true)
add('faster', 'Faster', { ']' }, function() engine.speed(state.speed + 0.1) end, true)
add('speed-normal', 'Usual speed', { 'BS' }, function() engine.speed(1) end)
add('part', 'Repeat a part (start, end, off)', { 'l' }, engine.part)
add('repeat', 'Repeat (list, one, off)', { 'r' }, engine.repeats)
add('shuffle', 'Shuffle the list', { 'Ctrl+r' }, engine.shuffle)

group = 'Sound'
add('louder', 'Louder', { 'UP' }, function() sound.volume(state.volume + 5) end, true)
add('quieter', 'Quieter', { 'DOWN' }, function() sound.volume(state.volume - 5) end, true)
add('mute', 'Sound on or off', { 'm' }, sound.mute)
add('next-sound', 'Next sound track', { 'b' }, subs.next_sound)
add('sound-later', 'Sound later', { 'Ctrl+=' }, function() sound.delay((state.audio_delay or 0) + 0.05) end, true)
add('sound-earlier', 'Sound earlier', { 'Ctrl+-' }, function() sound.delay((state.audio_delay or 0) - 0.05) end, true)
add('equalizer', 'Equalizer on or off', { 'e' }, function()
  prefs.set('equalizer', not prefs.equalizer)
  app.say(prefs.equalizer and 'Equalizer: ' .. prefs.preset or 'Equalizer is off', { symbol = 'adjust' })
end)

group = 'Window'
add('fullscreen', 'Full screen', { 'f', 'ENTER', 'F11' }, function() engine.set('fullscreen', not state.full) end)
add('mini', 'Small window on top', { 'i', 'Ctrl+m' }, window.mini)
add('on-top', 'Always on top', { 't' }, function()
  window.on_top()
  app.say(state.on_top and 'No longer on top' or 'Always on top', { symbol = 'mini' })
end)
add('size-half', 'Half size', { 'Alt+1' }, function() window.scale(0.5) end)
add('size-full', 'Size of the film', { 'Alt+2' }, function() window.scale(1) end)
add('size-double', 'Double size', { 'Alt+3' }, function() window.scale(2) end)
add('minimize', 'Minimize', { 'Ctrl+h' }, function() engine.set('window-minimized', true) end)
add('close', 'Close', { 'q', 'Ctrl+w', 'Ctrl+q' }, window.close)

group = 'Picture'
add('aspect', 'Next shape', { 'a' }, picture.next_aspect)
add('crop', 'Next cut', { 'c' }, picture.next_crop)
add('fill', 'Fill the window', { 'w' }, function()
  picture.set('fill', not picture.now.fill)
  app.say(picture.now.fill and 'Fills the window' or 'Whole picture', { symbol = 'picture' })
end)
add('turn-right', 'Turn right', { 'Alt+RIGHT' }, function() picture.turn(90) end)
add('turn-left', 'Turn left', { 'Alt+LEFT' }, function() picture.turn(-90) end)
add('flip-wide', 'Mirror', { 'Alt+h' }, function() picture.set('wide', not picture.now.wide) end)
add('flip-high', 'Upside down', { 'Alt+v' }, function() picture.set('high', not picture.now.high) end)
add('zoom-in', 'Zoom in', { '=', '+' }, function() picture.zoom(picture.now.zoom + 0.1) end, true)
add('zoom-out', 'Zoom out', { '-' }, function() picture.zoom(picture.now.zoom - 0.1) end, true)
add('zoom-reset', 'Without zoom', { '0' }, function() picture.zoom(0) end)
add('move-left', 'Move the picture left', { 'Ctrl+Shift+LEFT' }, function() picture.move(-0.02, 0) end, true)
add('move-right', 'Move the picture right', { 'Ctrl+Shift+RIGHT' }, function() picture.move(0.02, 0) end, true)
add('move-up', 'Move the picture up', { 'Ctrl+Shift+UP' }, function() picture.move(0, -0.02) end, true)
add('move-down', 'Move the picture down', { 'Ctrl+Shift+DOWN' }, function() picture.move(0, 0.02) end, true)
add('deinterlace', 'Deinterlace (automatic, on, off)', { 'd' }, function()
  local next = { auto = 'yes', yes = 'no', no = 'auto' }
  local names = { auto = 'automatic', yes = 'on', no = 'off' }
  picture.set('deinterlace', next[picture.now.deinterlace])
  app.say('Deinterlace: ' .. names[picture.now.deinterlace], { symbol = 'picture' })
end)

group = 'Subtitles'
add('next-subtitles', 'Next subtitles', { 'v' }, subs.next)
add('subtitles-later', 'Subtitles later', { 'x' }, function() subs.delay((state.sub_delay or 0) + 0.1) end, true)
add('subtitles-earlier', 'Subtitles earlier', { 'z' }, function() subs.delay((state.sub_delay or 0) - 0.1) end, true)
add('subtitles-larger', 'Larger subtitles', { 'Shift+UP' }, function() prefs.set('sub_size', math.min(250, prefs.sub_size + 10)) end, true)
add('subtitles-smaller', 'Smaller subtitles', { 'Shift+DOWN' }, function() prefs.set('sub_size', math.max(40, prefs.sub_size - 10)) end, true)

group = 'Files'
add('save-picture', 'Save this picture', { 's', 'Ctrl+s' }, function() keep.picture() end)
add('save-picture-plain', 'Save this picture without subtitles', { 'Shift+S' }, function() keep.picture('video') end)
add('record', 'Save a part (start, end)', { 'Ctrl+e' }, keep.record)
