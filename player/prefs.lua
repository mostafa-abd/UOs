--- The choices of the user, kept in settings.json.
local store = require 'store'

local PATH = store.config .. '/settings.json'

local standard = {
  resume = true,          -- goes on where a film was left
  next_file = true,       -- plays the next file of a folder
  show_length = false,    -- the whole time instead of the time that is left
  thumbs = true,          -- pictures above the time line
  hardware = true,        -- decodes with the graphics card
  visual = 'bars',        -- bars, wave or off
  picture_format = 'png',
  start_full = false,
  pause_in_back = false,  -- pauses when the window is minimized
  click_pauses = true,

  volume = 100,
  level = false,          -- the same loudness everywhere
  equalizer = false,
  bands = { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 },
  preset = 'Flat',
  channels = 'stereo',
  device = 'auto',

  sub_size = 100,
  sub_place = 100,
  sub_color = '#ffffff',
  sub_style = 'outline',
  sub_font = '',
  sub_bold = false,
  sub_encoding = 'auto',
  sub_force = false,

  keys = {},              -- id of an action = a list of its keys
}

local values = {}
for key, value in pairs(standard) do values[key] = value end
for key, value in pairs(store.read(PATH) or {}) do
  if type(value) == type(standard[key]) then values[key] = value end
end
if #values.bands ~= 10 then values.bands = standard.bands end

local prefs = { standard = standard }
local listeners = {}
local waiting

function prefs.set(name, value)
  assert(standard[name] ~= nil, name)
  values[name] = value
  for _, listener in ipairs(listeners) do listener(name, value) end
  -- A slider changes a choice many times in a second.
  if waiting then waiting:kill() end
  waiting = mp.add_timeout(1, prefs.save)
end

function prefs.on_change(listener) listeners[#listeners + 1] = listener end

--- Writes only what differs from the standard, so a better standard reaches everybody.
function prefs.save()
  if waiting then waiting:kill() end
  waiting = nil
  local changed = {}
  for key, value in pairs(values) do
    if value ~= standard[key] then changed[key] = value end
  end
  store.write(PATH, changed)
end

--- Before the player ends.
function prefs.flush()
  if waiting then prefs.save() end
end

return setmetatable(prefs, { __index = values })
