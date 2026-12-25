--- Follows mpv and tells it what to do. It is the only part that knows the names of its properties.
local app = require 'app'
local history = require 'history'
local prefs = require 'prefs'
local words = require 'words'

local engine = {}
local state = app.state

local function set(name, value) return mp.set_property_native(name, value) end
engine.set = set

function engine.follow()
  local function follow(property, name, standard)
    mp.observe_property(property, 'native', function(_, value)
      if value == nil then value = standard end
      app.change(name, value)
    end)
  end
  follow('pause', 'pause', false)
  follow('mute', 'mute', false)
  follow('speed', 'speed', 1)
  follow('duration', 'duration', 0)
  follow('fullscreen', 'full', false)
  follow('focused', 'focused', true)
  follow('window-minimized', 'minimized', false)
  follow('sub-delay', 'sub_delay', 0)
  follow('audio-delay', 'audio_delay', 0)
  follow('paused-for-cache', 'waiting', false)
  follow('playlist-pos-1', 'at', 0)
  follow('chapter', 'chapter')
  follow('shuffle', 'shuffle', false)
  mp.observe_property('idle-active', 'bool', function(_, idle) app.change('idle', idle and true or false) end)
  mp.observe_property('chapter-list', 'native', function(_, value) app.renew('chapters', value or {}) end)
  mp.observe_property('playlist', 'native', function(_, value) app.renew('playlist', value or {}) end)
  mp.observe_property('track-list', 'native', function(_, value) app.renew('tracks', value or {}) end)
  mp.observe_property('media-title', 'string', function(_, value) app.change('title', value or '') end)
  mp.observe_property('ab-loop-a', 'native', function(_, value) app.change('a', tonumber(value)) end)
  mp.observe_property('ab-loop-b', 'native', function(_, value) app.change('b', tonumber(value)) end)
  mp.observe_property('loop-file', 'native', function(_, value) app.change('repeat_one', value == 'inf' or value == true) end)
  mp.observe_property('loop-playlist', 'native', function(_, value) app.change('repeat_all', value == 'inf' or value == true) end)
end

--- The place is asked for only when somebody looks at it.
function engine.look()
  state.position = mp.get_property_number('time-pos') or state.position or 0
  local cached = mp.get_property_number('demuxer-cache-time')
  state.cached = mp.get_property_bool('demuxer-via-network') and cached or nil
  return state.position
end

local function kind_of(tracks)
  local sound, picture, still = false, false, false
  for _, track in ipairs(tracks) do
    if track.type == 'audio' then sound = true
    elseif track.type == 'video' and not track.albumart then
      if track.image then still = true else picture = true end
    end
  end
  return picture and 'video' or sound and 'music' or still and 'picture' or 'video'
end
engine.kind_of = kind_of

--- Before the tracks are chosen: what kind of file it is, and what was chosen for it the last time.
mp.add_hook('on_preloaded', 40, function()
  local tracks = mp.get_property_native('track-list') or {}
  state.path = mp.get_property('path')
  state.network = mp.get_property_bool('demuxer-via-network') or false
  app.change('kind', kind_of(tracks))
  local entry = history.find(state.path)
  local place = prefs.resume and not state.from_start and history.place(state.path)
  state.from_start = nil
  if place then
    set('file-local-options/start', tostring(place))
    state.resumed = place
  end
  if not entry then return end
  local function has(kind, id)
    for _, track in ipairs(tracks) do
      if track.type == kind and track.id == id then return true end
    end
  end
  if entry.audio and has('audio', entry.audio) then set('file-local-options/aid', entry.audio) end
  if entry.subtitle == 0 then set('file-local-options/sid', 'no')
  elseif entry.subtitle and has('sub', entry.subtitle) then set('file-local-options/sid', entry.subtitle) end
  if (entry.sub_delay or 0) ~= 0 then set('file-local-options/sub-delay', entry.sub_delay) end
  if (entry.audio_delay or 0) ~= 0 then set('file-local-options/audio-delay', entry.audio_delay) end
end)

mp.register_event('file-loaded', function()
  engine.look()
  state.metadata = mp.get_property_native('metadata') or {}
  app.renew('loaded', state.path)
  if state.resumed then
    app.say('Going on at ' .. words.clock(state.resumed), { symbol = 'clock', button = 'From the start', seconds = 4, act = function() engine.seek(0) end })
    state.resumed = nil
  end
  history.keep()
end)

mp.add_hook('on_unload', 50, function()
  engine.look()
  history.keep()
end)

mp.register_event('end-file', function(event)
  if event.reason == 'error' then
    local name = state.playlist[state.at or 0]
    app.say('Cannot play ' .. words.name(name and name.filename or state.path or 'this file', true), { symbol = 'info', seconds = 5 })
  end
  state.path = nil
  state.a, state.b, state.cached = nil, nil, nil
end)

--- Drops a place now and then, so a power cut costs a minute at most.
mp.add_periodic_timer(60, function()
  if state.path and not state.pause then
    engine.look()
    history.keep()
  end
end)

function engine.toggle()
  if state.idle then return app.run('open') end
  -- At the very end, playing starts again.
  if state.pause and mp.get_property_bool('eof-reached') then mp.commandv('seek', 0, 'absolute') end
  set('pause', not state.pause)
end

--- `rough` jumps to the nearest full picture, for dragging.
function engine.seek(seconds, rough)
  if state.idle then return end
  mp.commandv('seek', seconds, 'absolute+' .. (rough and 'keyframes' or 'exact'))
  state.position = seconds
  app.renew('jumped', seconds)
end

function engine.step(seconds)
  if state.idle then return end
  mp.commandv('seek', seconds, 'relative+' .. (math.abs(seconds) > 5 and 'keyframes' or 'exact'))
  engine.look()
  app.renew('jumped', state.position)
end

--- The next or previous one of the list. "Previous" first goes back to the start of the file.
function engine.other(by)
  if by < 0 and engine.look() > 5 then return engine.seek(0) end
  if #state.playlist < 2 then
    if by > 0 then return end
    return engine.seek(0)
  end
  state.from_start = state.kind == 'music'
  mp.commandv(by > 0 and 'playlist-next' or 'playlist-prev', 'weak')
end

function engine.speed(value)
  value = math.max(0.25, math.min(4, math.floor(value * 100 + 0.5) / 100))
  set('speed', value)
  app.say(words.number(value) .. '×', { symbol = 'clock' })
end

--- First press: the start of the part. Second: its end. Third: no part.
function engine.part()
  if state.idle then return end
  engine.look()
  if not state.a then
    set('ab-loop-a', state.position)
    app.say('Repeat from ' .. words.clock(state.position) .. '. Press again at the end.', { symbol = 'again', seconds = 3 })
  elseif not state.b then
    if state.position <= state.a + 0.1 then return app.say('The end has to be after the start', { symbol = 'again' }) end
    set('ab-loop-b', state.position)
    app.say('Repeating ' .. words.clock(state.a) .. ' – ' .. words.clock(state.position), { symbol = 'again' })
  else
    set('ab-loop-a', 'no')
    set('ab-loop-b', 'no')
    app.say('No part is repeated', { symbol = 'again' })
  end
end

--- Goes round: no repeat, all, one.
function engine.repeats()
  if state.repeat_one then
    set('loop-file', 'no')
    app.say('Repeat is off', { symbol = 'again' })
  elseif state.repeat_all or #state.playlist < 2 then
    set('loop-playlist', 'no')
    set('loop-file', 'inf')
    app.say('Repeats this one', { symbol = 'again' })
  else
    set('loop-playlist', 'inf')
    app.say('Repeats the list', { symbol = 'again' })
  end
end

--- "off", "all" or "one".
function engine.set_repeat(how)
  set('loop-file', how == 'one' and 'inf' or 'no')
  set('loop-playlist', how == 'all' and 'inf' or 'no')
end

function engine.shuffle()
  set('shuffle', not state.shuffle)
  mp.commandv(state.shuffle and 'playlist-unshuffle' or 'playlist-shuffle')
  -- What plays comes first, so all the others are still to come.
  if not state.shuffle then engine.lift(mp.get_property_number('playlist-pos') or 0) end
  app.say(state.shuffle and 'In order' or 'Shuffled', { symbol = 'shuffle' })
end

--- Moves one of the list to its start. The places begin with 0.
function engine.lift(at)
  if at > 0 then mp.commandv('playlist-move', at, 0) end
end

--- Plays, moves or removes one of the list. `to` is its place afterwards. The places begin with 0.
function engine.list(what, from, to)
  local count = #state.playlist
  if not from or from < 0 or from >= count then return end
  if what == 'play' then
    state.from_start = state.kind == 'music'
    mp.commandv('playlist-play-index', from)
    set('pause', false)
  elseif what == 'remove' then
    mp.commandv('playlist-remove', from)
  elseif what == 'move' and to and to >= 0 and to < count and to ~= from then
    -- mpv puts it in front of the one at the second place, as it is numbered before.
    mp.commandv('playlist-move', from, to > from and to + 1 or to)
  end
end

--- `paths` are files, folders, addresses or playlists.
--- options: { add, next = right after what plays, only = nothing else of the folder, at = the one to begin with, from_start,
---   shuffle = true or false for a new list, or nil as it was }
function engine.open(paths, options)
  options = options or {}
  if #paths == 0 then return end
  -- One film brings the others of its folder along. A list that somebody chose stays as it is.
  set('autocreate-playlist', #paths == 1 and prefs.next_file and not options.only and 'same' or 'no')
  state.from_start = options.from_start
  if options.at then
    mp.commandv('stop')
    for _, path in ipairs(paths) do mp.commandv('loadfile', path, 'append') end
    local at, shuffle = options.at - 1, options.shuffle
    if shuffle == nil then shuffle = state.shuffle or false else set('shuffle', shuffle) end
    if shuffle then
      mp.commandv('playlist-shuffle')
      -- The one that somebody chose begins, and the others come after it as they were mixed.
      for place = 0, #paths - 1 do
        if mp.get_property('playlist/' .. place .. '/filename') == paths[at + 1] then
          engine.lift(place)
          break
        end
      end
      at = 0
    end
    mp.commandv('playlist-play-index', at)
  else
    local count, now = mp.get_property_number('playlist-count') or 0, mp.get_property_number('playlist-pos') or -1
    for at, path in ipairs(paths) do
      mp.commandv('loadfile', path, options.add and 'append-play' or at == 1 and 'replace' or 'append')
      if options.next and now >= 0 and count > now + 1 then mp.commandv('playlist-move', count + at - 1, now + at) end
    end
  end
  if not options.add then set('pause', false) end
end

return engine
