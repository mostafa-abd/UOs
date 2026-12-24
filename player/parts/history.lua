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

--- Where the current file is now.
function history.keep()
  local state = app.state
  if not state.path or not state.kind or state.kind == 'picture' then return end
  history.note(state.path, {
    title = state.title, kind = state.kind, duration = state.duration > 0 and state.duration or nil,
    place = state.duration > 0 and state.position or nil,
    audio = state.chosen_audio, subtitle = state.chosen_subtitle, sub_delay = state.sub_delay, audio_delay = state.audio_delay,
  })
end

return history
