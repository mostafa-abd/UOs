--- Keeps a picture of the film, or a part of it as a file of its own.
local app = require 'app'
local engine = require 'engine'
local places = require 'places'
local prefs = require 'prefs'
local store = require 'store'
local words = require 'words'

local keep = {}
local state = app.state

local function stamp(seconds) return (words.clock(seconds):gsub(':', '.')) end
--- Short enough that the time behind it always fits into the name of the file.
local function title() return words.cut(state.path and not words.is_address(state.path) and words.name(state.path) or state.title, 150) end

--- `flags`: "video" as it is in the film, "subtitles" with them.
function keep.picture(flags)
  if state.idle or state.kind == 'music' then return end
  local path = places.free(places.folder('PICTURES'), title() .. ' ' .. stamp(engine.look()), prefs.picture_format)
  mp.command_native_async({ name = 'screenshot-to-file', filename = path, flags = flags or 'subtitles' }, function(ok)
    app.say(ok and 'Saved in Pictures' or 'The picture could not be saved', { symbol = 'picture', seconds = 2 })
  end)
end

local CONTAINERS = { mp4 = 'mp4', m4v = 'mp4', mov = 'mov', mkv = 'mkv', webm = 'webm', mp3 = 'mp3', m4a = 'm4a', flac = 'flac', ogg = 'ogg', opus = 'opus', wav = 'wav', ts = 'ts' }

--- What FFmpeg has to do to copy this part without changing it.
function keep.command(from, to, path, target)
  return { 'ffmpeg', '-v', 'error', '-nostdin', '-y', '-ss', ('%.3f'):format(from), '-to', ('%.3f'):format(to), '-i', path,
    '-map', '0:v?', '-map', '0:a?', '-map', '0:s?', '-c', 'copy', '-avoid_negative_ts', 'make_zero', target }
end

function keep.save(from, to)
  local network = state.network or words.is_address(state.path)
  local last = network and 'mkv' or CONTAINERS[places.end_of(state.path)] or 'mkv'
  local folder = places.folder(state.kind == 'music' and 'MUSIC' or 'VIDEOS')
  local target = places.free(folder, ('%s %s-%s'):format(title(), stamp(from), stamp(to)), last)
  local function done(ok)
    app.say(ok and 'Saved in ' .. (state.kind == 'music' and 'Music' or 'Movies') or 'The part could not be saved', { symbol = 'record', seconds = 3 })
    if not ok then os.remove(target) end
  end
  app.say('Saving the part…', { symbol = 'record', seconds = 20 })
  if network then
    -- Only what is in memory still can be written.
    mp.command_native_async({ name = 'dump-cache', start = from, ['end'] = to, filename = target }, function(ok) done(ok) end)
  else
    store.start(keep.command(from, to, state.path, target), done)
  end
end

--- The first press begins, the second writes the file. With a chosen part, that is written.
function keep.record()
  if state.idle or state.kind == 'picture' then return end
  if state.a and state.b then return keep.save(state.a, state.b) end
  local now = engine.look()
  if not state.recording then
    app.change('recording', now)
    app.say('Recording. Press again to save.', { symbol = 'record', seconds = 2.5 })
    return
  end
  local from, to = math.min(state.recording, now), math.max(state.recording, now)
  app.change('recording', nil)
  if to - from < 0.5 then return app.say('The part is too short', { symbol = 'record' }) end
  keep.save(from, to)
end

mp.register_event('end-file', function() app.change('recording', nil) end)

return keep
