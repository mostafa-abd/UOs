--- What a song looks like: its cover on a soft background, with bars that move with the sound.
local app = require 'app'
local engine = require 'engine'
local prefs = require 'prefs'
local store = require 'store'
local utils = require 'mp.utils'

local stage = {}
local state = app.state

--- The size of the picture, and the place of the cover on it.
stage.W, stage.H = 800, 500
stage.COVER = { x = 48, y = 66, size = 272 }

local round = "geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='%d*clip(%d.5-hypot(max(0,abs(X-(W-1)/2)-(W/2-%d)),max(0,abs(Y-(H-1)/2)-(H/2-%d))),0,1)'"

--- FFmpeg draws the background, the shadow and the cover once.
function stage.command(source, stream, target, scale)
  local w, h, cover = stage.W * scale, stage.H * scale, stage.COVER
  local size, r = cover.size * scale, 14 * scale
  local graph = table.concat({
    ('[0:%s]format=rgb24,split[a][b]'):format(stream or 'v:0'),
    ('[a]scale=64:40:force_original_aspect_ratio=increase,crop=64:40,gblur=sigma=7,eq=saturation=1.25,lutrgb=r=val*0.4+6:g=val*0.4+6:b=val*0.4+8,scale=%d:%d:flags=bicubic,format=rgb24[back]'):format(w, h),
    ('[b]scale=%d:%d:force_original_aspect_ratio=increase:flags=lanczos,crop=%d:%d,format=rgba,'):format(size, size, size, size) .. round:format(255, r, r, r) .. '[cover]',
    ('color=black:s=%dx%d,format=rgba,'):format(size, size) .. round:format(150, r, r, r) .. (',pad=iw+%d:ih+%d:%d:%d:color=black@0,gblur=sigma=%d[shadow]'):format(120 * scale, 120 * scale, 60 * scale, 60 * scale, 16 * scale),
    ('[back][shadow]overlay=%d:%d:shortest=0:format=rgb[one]'):format((cover.x - 60) * scale, (cover.y - 50) * scale),
    ('[one][cover]overlay=%d:%d:format=rgb'):format(cover.x * scale, cover.y * scale),
  }, ';')
  return { 'ffmpeg', '-v', 'error', '-nostdin', '-y', '-i', source, '-filter_complex', graph, '-frames:v', '1', '-c:v', 'bmp', target }
end

--- Without a cover: a quiet slope of colors that belongs to the album. ui draws a note on it.
function stage.plain_command(name, target, scale)
  local hue = 0
  for at = 1, #name do hue = (hue * 31 + name:byte(at)) % 360 end
  local function color(turn, light)
    local h = (hue + turn) % 360 / 60
    local x = 1 - math.abs(h % 2 - 1)
    local rgb = h < 1 and { 1, x, 0 } or h < 2 and { x, 1, 0 } or h < 3 and { 0, 1, x } or h < 4 and { 0, x, 1 } or h < 5 and { x, 0, 1 } or { 1, 0, x }
    local out = {}
    for at = 1, 3 do out[at] = ('%02x'):format(math.floor((0.25 + 0.75 * rgb[at]) * light * 255)) end
    return '0x' .. table.concat(out)
  end
  return { 'ffmpeg', '-v', 'error', '-nostdin', '-y', '-f', 'lavfi', '-i',
    ('gradients=s=%dx%d:c0=%s:c1=%s:x0=0:y0=0:x1=%d:y1=%d:n=2:d=1'):format(stage.W * scale, stage.H * scale, color(0, 0.34), color(48, 0.16), stage.W * scale, stage.H * scale),
    '-frames:v', '1', '-c:v', 'bmp', target }
end

local BARS, RATE = 50, 20
--- The picture with moving bars or a wave, and the sound beside it. `track` is the number of the sound track.
--- Only the lower part of the picture is mixed, and only its light, so a slow processor manages it too.
function stage.graph(track, file, visual, scale)
  local w, h = stage.W * scale, stage.H * scale
  local high = 180 * scale
  local each = w / BARS
  local still = ('loop=loop=-1:size=1,setpts=N/%d/TB'):format(RATE)
  local mix = 'blend=c0_mode=%s:c1_mode=normal:c2_mode=normal:shortest=1'
  local parts = { ('[aid%d]asplit=2[ao][heard]'):format(track) }
  local function add(text, ...) parts[#parts + 1] = select('#', ...) > 0 and text:format(...) or text end
  if visual == 'wave' then
    add('[heard]aformat=channel_layouts=mono,showwaves=s=%dx%d:mode=cline:rate=%d:scale=sqrt:colors=0x404040,format=yuv420p,lutyuv=y=val-16[bars]', w, high, RATE)
  else
    -- One narrow picture of the sound, drawn wide. A second picture cuts it into bars.
    add('[heard]aformat=channel_layouts=stereo,showcqt=s=%dx%d:fps=%d:bar_h=%d:axis_h=0:sono_h=0:bar_g=3:bar_v=16:count=1:timeclamp=0.1:basefreq=40:endfreq=14000:cscheme=1|1|1|1|1|1,format=yuv420p,lutyuv=y=(val-16)*1.16,scale=%d:%d:flags=neighbor[tall]',
      BARS, high / 2, RATE, high / 2, w, high)
    add("color=black:s=%dx%d:r=%d,format=yuv420p,trim=end_frame=1,geq=lum='if(lt(mod(X\\,%d)\\,%d)\\,66\\,0)':cb=128:cr=128,%s[comb]", w, high, RATE, each, math.floor(each * 0.62), still)
    add('[tall][comb]' .. mix:format('multiply') .. '[bars]')
  end
  add("movie=filename='%s',format=yuv420p,split[whole][part]", file)
  add('[whole]%s[still]', still)
  add('[part]crop=%d:%d:0:%d,%s[low]', w, high, h - high, still)
  add('[low][bars]' .. mix:format('addition') .. '[lit]')
  add('[still][lit]overlay=0:%d:shortest=1:format=yuv420[vo]', h - high)
  return table.concat(parts, ';')
end

--- A cover beside the song, when there is none in it.
function stage.cover_file(path)
  local folder = path:match('^(.*)/[^/]*$') or '.'
  for _, name in ipairs({ 'cover.jpg', 'Cover.jpg', 'folder.jpg', 'Folder.jpg', 'cover.png', 'front.jpg', 'Front.jpg', 'AlbumArt.jpg', 'album.jpg', 'folder.png' }) do
    if utils.file_info(folder .. '/' .. name) then return folder .. '/' .. name end
  end
end

local kept, turn = nil, 0
--- Draws the picture for the song that opens. The same album keeps its picture.
local function draw_still()
  local scale = app.software and 1 or 2
  local metadata = mp.get_property_native('metadata') or {}
  local album = metadata.album or metadata.ALBUM or ''
  local source, stream
  for _, track in ipairs(mp.get_property_native('track-list') or {}) do
    if track.albumart and not track.external and track['ff-index'] then source, stream = state.path, tostring(track['ff-index']) end
  end
  if not source and not state.network then source = stage.cover_file(state.path) end
  local folder = state.path:match('^(.*)/') or state.path
  local key = album ~= '' and folder .. '\n' .. album .. (source and '1' or '0') or state.path
  if kept and kept.key == key and utils.file_info(kept.file) then return kept end
  if kept then os.remove(kept.file) end
  turn = turn % 1000 + 1
  local still = { key = key, file = ('%s/stage-%d.bmp'):format(store.brief, turn), cover = source ~= nil }
  local result = source and store.run(stage.command(source, stream, still.file, scale))
  if not result or result.status ~= 0 or not utils.file_info(still.file) then
    still.cover = false
    result = store.run(stage.plain_command(album ~= '' and album or state.title or state.path, still.file, scale))
  end
  kept = result and result.status == 0 and still or nil
  return kept
end

--- Before the song starts: chooses what the window shows. Without a window nothing is drawn.
mp.add_hook('on_preloaded', 60, function()
  state.cover = false
  if state.kind ~= 'music' then
    engine.set('file-local-options/lavfi-complex', '')
    return
  end
  engine.set('file-local-options/sid', 'no')
  stage.still = nil
  if not state.window then return engine.set('file-local-options/vid', 'no') end
  local still = draw_still()
  if not still then return engine.set('file-local-options/vid', 'no') end
  state.cover = still.cover
  local sounds = 0
  for _, track in ipairs(mp.get_property_native('track-list') or {}) do
    if track.type == 'audio' then sounds = sounds + 1 end
  end
  if prefs.visual ~= 'off' and sounds > 0 then
    engine.set('file-local-options/lavfi-complex', stage.graph(state.chosen_audio or 1, still.file, prefs.visual, app.software and 1 or 2))
  else
    -- It is too late for files beside the song, so the picture follows when the song is open.
    engine.set('file-local-options/vid', 'no')
    stage.still = still.file
  end
end)

mp.register_event('file-loaded', function()
  if stage.still then mp.commandv('video-add', stage.still, 'select') end
end)
mp.register_event('shutdown', function()
  if kept then os.remove(kept.file) end
end)

--- Opens the song again at the same place, after the window came or went or the choice changed.
function stage.renew()
  if state.kind ~= 'music' or state.idle then return end
  engine.look()
  engine.set('start', tostring(state.position))
  mp.commandv('playlist-play-index', 'current')
  mp.add_timeout(0.5, function() engine.set('start', 'none') end)
end

return stage
