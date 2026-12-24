--- Small pictures above the time line. FFmpeg makes them one by one, as long as it is quick.
local app = require 'app'
local prefs = require 'prefs'
local store = require 'store'
local words = require 'words'

local thumbs = {}
local state = app.state

--- A computer that needs longer for one of them gets none.
local SLOW = 1.2
local made, count, busy, wanted, slow, turn = {}, 0, false, nil, 0, 0

--- mpv 0.40 forgets the fourth byte when the processor draws, and adds the picture to what is below it. There
--- the picture lies on a black box (see hover.lua), and with nothing in the fourth byte the sum is right.
function thumbs.flat(bytes) return (bytes:gsub('(...).', '%1\0')) end

--- Makes the corners of a picture in memory round. Four bytes are one point.
function thumbs.rounded(bytes, w, h, radius)
  if #bytes ~= w * h * 4 then return bytes end
  local rows = {}
  for y = 0, h - 1 do
    local from = y * w * 4
    local edge = y < radius and radius - y - 0.5 or y >= h - radius and y - (h - radius) + 0.5 or nil
    if edge then
      local row = { bytes:byte(from + 1, from + w * 4) }
      for x = 0, radius - 1 do
        local over = radius - x - 0.5
        local cover = math.max(0, math.min(1, radius + 0.5 - math.sqrt(over * over + edge * edge)))
        if cover < 1 then
          for part = 1, 4 do
            local left, right = x * 4 + part, (w - 1 - x) * 4 + part
            row[left], row[right] = math.floor(row[left] * cover), math.floor(row[right] * cover)
          end
        end
      end
      local letters = {}
      for at = 1, #row do letters[at] = string.char(row[at]) end
      rows[#rows + 1] = table.concat(letters)
    else
      rows[#rows + 1] = bytes:sub(from + 1, from + w * 4)
    end
  end
  return table.concat(rows)
end

function thumbs.works() return prefs.thumbs and state.kind == 'video' and state.path and not state.network and slow < 3 and state.duration > 5 end

--- How large they are, in pixels.
function thumbs.size(unit)
  local params = mp.get_property_native('video-params') or {}
  local aspect = params.aspect and params.aspect > 0 and params.aspect or 16 / 9
  local w = math.min(176, 118 * aspect)
  local h = w / aspect
  return math.max(8, math.floor(w * unit / 2) * 2), math.max(8, math.floor(h * unit / 2) * 2)
end

local function step() return math.max(1, state.duration / 160) end

local function make()
  if busy or not wanted then return end
  local job = wanted
  wanted, busy = nil, true
  local mine, began = turn, mp.get_time()
  local file = ('%s/thumb-%d-%d'):format(store.brief, turn, job.at)
  store.start({ 'nice', '-n', '10', 'ffmpeg', '-v', 'error', '-nostdin', '-y', '-threads', '1', '-noaccurate_seek', '-skip_frame', 'nokey',
    '-ss', ('%.2f'):format(job.at * step()), '-i', state.path, '-map', '0:v:0', '-frames:v', '1', '-an', '-sn',
    '-vf', ('scale=%d:%d:flags=fast_bilinear,format=bgra'):format(job.w, job.h), '-f', 'rawvideo', file }, function(ok)
    busy = false
    if mine ~= turn then
      os.remove(file)
      return
    end
    slow = mp.get_time() - began > SLOW and slow + 1 or 0
    local source = ok and io.open(file, 'rb')
    if source then
      local bytes = source:read('*a')
      source:close()
      if #bytes == job.w * job.h * 4 then
        local target = io.open(file, 'wb')
        bytes = thumbs.rounded(bytes, job.w, job.h, math.floor(7 * job.unit))
        target:write(app.software and thumbs.flat(bytes) or bytes)
        target:close()
        made[job.at] = { file = file, w = job.w, h = job.h }
        count = count + 1
        job.done()
      end
    end
    make()
  end)
end

--- The picture for this second, or the nearest one while it is being made. `done` tells when it is there.
function thumbs.at(seconds, unit, done)
  local at = math.floor(seconds / step() + 0.5)
  local w, h = thumbs.size(unit)
  if not made[at] or made[at].w ~= w then
    wanted = { at = at, w = w, h = h, unit = unit, done = done }
    make()
  end
  for away = 0, 4 do
    local near = made[at - away] or made[at + away]
    if near and near.w == w then return near end
  end
end

local function clear()
  for _, thumb in pairs(made) do os.remove(thumb.file) end
  made, count, wanted, slow, turn = {}, 0, nil, 0, turn + 1
end
mp.register_event('end-file', clear)
mp.register_event('shutdown', clear)

return thumbs
