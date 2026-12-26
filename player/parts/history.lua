--- Remembers what was played and where it was left. Everything is in one file that can be cleared.
local app = require 'app'
local store = require 'store'

local history = {}
local PATH = store.state .. '/recent.json'
local MOST = 200

local list = store.read(PATH) or {}
if type(list) ~= 'table' or type(list.files) ~= 'table' then list = { files = {} } end

function history.all() return list.files end

function history.find(path)
  for at, entry in ipairs(list.files) do
    if entry.path == path then return entry, at end
  end
end

local function save() store.write(PATH, list) end

--- Whether a file lies in an open folder with a password. Such a file leaves nothing outside of it.
--- `mounts` is /proc/self/mountinfo. The bridge reads it in the same way (system/src/vault/cipher.rs).
function history.is_secret(path, mounts)
  if not mounts then
    local file = io.open('/proc/self/mountinfo', 'r')
    mounts = file and file:read('*a') or ''
    if file then file:close() end
  end
  for line in mounts:gmatch('[^\n]+') do
    local place = line:match(' %- fuse%.gocryptfs universal%-os%-locked ') and line:match('^%S+ %S+ %S+ %S+ (%S+)')
    -- A space is written as "\040" in that list.
    place = place and place:gsub('\\(%d%d%d)', function(digits) return string.char(tonumber(digits, 8)) end)
    if place and path:sub(1, #place + 1) == place .. '/' then return true end
  end
  return false
end

--- Puts the file on top. `values` are the fields to remember.
function history.note(path, values)
  local entry, at = history.find(path)
  if at then table.remove(list.files, at) end
  entry = entry or { path = path }
  for key, value in pairs(values) do entry[key] = value end
  entry.date = os.time()
  table.insert(list.files, 1, entry)
  while #list.files > MOST do table.remove(list.files) end
  save()
end

--- The second to go on from, or nil. Songs and the last moments of a film start again.
function history.place(path)
  local entry = history.find(path)
  if not entry or not entry.place or entry.kind == 'music' and (entry.duration or 0) < 1200 then return nil end
  if entry.place < 15 or (entry.duration and entry.place > entry.duration * 0.97) then return nil end
  return entry.place
end

function history.remove(path)
  local _, at = history.find(path)
  if at then
    table.remove(list.files, at)
    save()
  end
end

function history.clear()
  list = { files = {} }
  save()
end

--- Films that were secret once. The folder may be locked while one still plays.
local secrets = {}

--- Forgets the files in a folder that was locked just now. An empty text stands for all files.
function history.forget_below(folder)
  local start = folder .. '/'
  local function is_below(path) return folder == '' or path:sub(1, #start) == start end
  if folder ~= '' and app.state.path and is_below(app.state.path) then secrets[app.state.path] = true end
  local before = #list.files
  for at = before, 1, -1 do
    if is_below(list.files[at].path or '') then table.remove(list.files, at) end
  end
  if #list.files < before then save() end
end

--- Where the current file is now.
function history.keep()
  local state = app.state
  if not state.path or not state.kind or state.kind == 'picture' then return end
  secrets[state.path] = secrets[state.path] or history.is_secret(state.path) or nil
  if secrets[state.path] then return history.remove(state.path) end
  history.note(state.path, {
    title = state.title, kind = state.kind, duration = state.duration > 0 and state.duration or nil,
    place = state.duration > 0 and state.position or nil,
    audio = state.chosen_audio, subtitle = state.chosen_subtitle, sub_delay = state.sub_delay, audio_delay = state.audio_delay,
  })
end

return history
