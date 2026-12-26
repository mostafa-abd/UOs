--- Volume above 100 %, the equalizer, the same loudness everywhere, and the channels.
local app = require 'app'
local engine = require 'engine'
local prefs = require 'prefs'

local sound = {}
local state = app.state

sound.BANDS = { 31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000 }
sound.NAMES = { '31', '62', '125', '250', '500', '1K', '2K', '4K', '8K', '16K' }
sound.MOST = 12

--- Our own curves, in dB for each band.
sound.PRESETS = {
  { 'Flat', { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 } },
  { 'Bass', { 7, 6, 5, 3, 1, 0, 0, 0, 0, 0 } },
  { 'Less Bass', { -7, -6, -5, -3, -1, 0, 0, 0, 0, 0 } },
  { 'Treble', { 0, 0, 0, 0, 0, 1, 2.5, 4, 5, 6 } },
  { 'Voice', { -5, -4, -2, 0, 2, 4, 4, 3, 1, -1 } },
  { 'Small Speakers', { 4, 5, 4, 2, 0, 0, 1, 2, 2, 1 } },
  { 'Headphones', { 3, 4, 2, 0, -1, 0, 1, 2, 3, 3 } },
  { 'Night', { -4, -3, -1, 1, 3, 3, 3, 1, -1, -3 } },
  { 'Classical', { 3, 2, 1, 0, 0, 0, -1, 0, 2, 3 } },
  { 'Dance', { 6, 5, 2, 0, -1, -1, 0, 2, 3, 3 } },
  { 'Jazz', { 3, 2, 1, 2, -1, -1, 0, 1, 2, 3 } },
  { 'Pop', { -1, 1, 3, 4, 3, 1, 0, -1, -1, 0 } },
  { 'Rock', { 5, 4, 2, 0, -1, 0, 1, 3, 4, 4 } },
}

--- 100 to 200 percent are up to four times as loud. The limiter keeps the sound from breaking.
function sound.gain(volume) return 1 + math.max(0, volume - 100) / 100 * 3 end

local CHANNELS = {
  mono = 'pan=stereo|c0=0.5*FL+0.5*FR|c1=0.5*FL+0.5*FR',
  swap = 'pan=stereo|c0=FR|c1=FL',
  left = 'pan=stereo|c0=FL|c1=FL',
  right = 'pan=stereo|c0=FR|c1=FR',
}

--- The filters for these choices, as mpv wants them. `volume` is that of the player, 0 to 200.
function sound.filters(choices, volume)
  local list = {}
  if CHANNELS[choices.channels] then
    list[#list + 1] = { name = 'lavfi', label = 'channels', params = { graph = 'aformat=channel_layouts=stereo,' .. CHANNELS[choices.channels] } }
  end
  if choices.equalizer then
    local parts = {}
    for at, frequency in ipairs(sound.BANDS) do
      parts[at] = ('equalizer@b%d=f=%d:t=o:w=1:g=%.1f'):format(at, frequency, choices.bands[at] or 0)
    end
    list[#list + 1] = { name = 'lavfi', label = 'equalizer', params = { graph = table.concat(parts, ',') } }
  end
  if choices.level then
    list[#list + 1] = { name = 'lavfi', label = 'level', params = { graph = 'dynaudnorm=f=250:g=15:p=0.9:m=8' } }
  end
  if volume > 100 or choices.equalizer then
    list[#list + 1] = { name = 'lavfi', label = 'limit', params = {
      graph = ('alimiter@l=level_in=%.2f:limit=0.97:attack=5:release=80:level=0:latency=1'):format(sound.gain(volume)) } }
  end
  return list
end

local function shape(filters)
  local names = {}
  for _, filter in ipairs(filters) do names[#names + 1] = filter.label end
  return table.concat(names, ' ') .. prefs.channels
end

local now
--- Sends new numbers to filters that run already, so nothing is heard of the change.
local function apply()
  local filters = sound.filters(prefs, state.volume)
  local new = shape(filters)
  if new == now then
    for _, filter in ipairs(filters) do
      if filter.label == 'limit' then
        mp.commandv('af-command', 'limit', 'level_in', ('%.2f'):format(sound.gain(state.volume)), 'alimiter@l')
      elseif filter.label == 'equalizer' then
        for at = 1, 10 do mp.commandv('af-command', 'equalizer', 'gain', ('%.1f'):format(prefs.bands[at]), 'equalizer@b' .. at) end
      end
    end
  else
    now = new
    engine.set('af', filters)
  end
end

local waiting = false
local function soon()
  if waiting then return end
  waiting = true
  mp.add_timeout(0.04, function()
    waiting = false
    apply()
  end)
end

local function symbol()
  if state.mute or state.volume == 0 then return 'mute' end
  return state.volume < 50 and 'quiet' or 'volume'
end

function sound.volume(value, quiet)
  value = math.max(0, math.min(200, math.floor(value + 0.5)))
  if state.mute and value > 0 then engine.set('mute', false) end
  local louder = state.volume > 100 or value > 100
  app.change('volume', value)
  engine.set('volume', math.min(value, 100))
  if louder then soon() end
  prefs.set('volume', value)
  if not quiet then
    app.say(('Volume %d%%'):format(value), { symbol = symbol(), level = value / 200, color = value > 100 and '#ff9f0a' or nil })
  end
end

function sound.mute()
  engine.set('mute', not state.mute)
  app.say(state.mute and 'Sound is on' or 'Sound is off', { symbol = state.mute and 'volume' or 'mute' })
end

function sound.preset(name)
  for _, preset in ipairs(sound.PRESETS) do
    if preset[1] == name then
      prefs.set('bands', { (table.unpack or unpack)(preset[2]) })
      prefs.set('preset', name)
      prefs.set('equalizer', name ~= 'Flat')
    end
  end
end

function sound.band(at, value)
  local bands = { (table.unpack or unpack)(prefs.bands) }
  bands[at] = math.floor(value * 2 + 0.5) / 2
  prefs.set('bands', bands)
  prefs.set('preset', 'Custom')
  if not prefs.equalizer then prefs.set('equalizer', true) end
end

function sound.delay(seconds)
  engine.set('audio-delay', math.floor(seconds * 1000 + 0.5) / 1000)
  app.say(('Sound %+d ms'):format(math.floor(seconds * 1000 + 0.5)), { symbol = 'volume' })
end

--- Name and description of each output.
function sound.devices()
  local list = {}
  for _, device in ipairs(mp.get_property_native('audio-device-list') or {}) do
    -- The same speaker is there once more for each older way to reach it.
    if device.name == 'auto' or device.name:match('^pipewire/') then
      list[#list + 1] = { device.name, device.name == 'auto' and 'As the system' or device.description }
    end
  end
  return list
end

--- The picture waits for the sound. When a sound card hangs, everything would stand still, so after some
--- seconds it goes on without sound. `hangs` is the time when that happened.
local stood, last, hangs = 0, nil, nil
local function listen()
  local output = mp.get_property('current-ao')
  local waits = state.idle or state.pause or not output or output == 'null' or mp.get_property_bool('core-idle') or mp.get_property_bool('seeking')
  local place = not waits and mp.get_property_number('time-pos') or nil
  stood = place and place == last and stood + 1 or 0
  last = place
  if stood < 3 then return end
  stood, hangs = 0, mp.get_time()
  engine.set('ao', 'null')
  mp.commandv('ao-reload')
  app.say('The sound card does not respond. This plays without sound.', { symbol = 'info', seconds = 6 })
end

--- Tries the sound again.
local function again()
  if hangs then engine.set('ao', '') end
  hangs = nil
end

--- Headphones that slept for a moment are soon there again. So the next file and the end of a pause try
--- the sound once more, but only once a minute, because each try can hold up the picture for some seconds.
local function retry()
  if not hangs or state.idle or state.pause or mp.get_time() - hangs < 60 then return end
  again()
  mp.commandv('ao-reload')
end

function sound.start()
  mp.add_periodic_timer(1, listen)
  app.watch({ 'loaded', 'pause' }, retry)
  engine.set('volume', math.min(prefs.volume, 100))
  if prefs.device ~= 'auto' then engine.set('audio-device', prefs.device) end
  apply()
  prefs.on_change(function(name)
    if name == 'bands' or name == 'equalizer' or name == 'level' or name == 'channels' then soon() end
    if name == 'device' then
      again()
      engine.set('audio-device', prefs.device)
    end
  end)
end

return sound
