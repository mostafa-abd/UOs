--- Tells the shell what plays, and does what it asks. The bridge reads and writes on a socket of the user.
local app = require 'app'
local engine = require 'engine'
local utils = require 'mp.utils'
local window = require 'window'

local share = {}
local state = app.state

local waiting = false
local function publish()
  waiting = false
  engine.look()
  local tags = {}
  for key, value in pairs(state.metadata or {}) do tags[key:lower()] = value end
  local list = {}
  for at, item in ipairs(state.playlist) do
    if at > 500 then break end
    list[at] = item.filename
  end
  mp.set_property_native('user-data/player', {
    open = not state.idle, kind = state.kind or '', path = state.path or '', title = state.title or '', artist = tags.artist or '', album = tags.album or '',
    paused = state.pause or false, position = state.position or 0, duration = state.duration or 0, speed = state.speed or 1, volume = state.volume, muted = state.mute or false,
    at = state.at or 0, list = list, shuffle = state.shuffle or false, ['repeat'] = state.repeat_one and 'one' or state.repeat_all and 'all' or 'off', window = state.window or false,
  })
end

--- Several changes at once are told once.
function share.soon()
  if waiting then return end
  waiting = true
  mp.add_timeout(0.05, publish)
end

function share.start()
  app.watch({ 'pause', 'idle', 'title', 'loaded', 'jumped', 'speed', 'volume', 'mute', 'playlist', 'at', 'duration', 'shuffle', 'repeat_one', 'repeat_all', 'shown' }, share.soon)
  mp.register_event('playback-restart', share.soon)

  --- One of the actions, by its id.
  mp.register_script_message('run', function(id) app.run(id) end)
  mp.register_script_message('seek', function(seconds)
    local number = tonumber(seconds)
    if number then engine.seek(math.max(0, number)) end
  end)
  mp.register_script_message('volume', function(value)
    local number = tonumber(value)
    if number then require('sound').volume(number, true) end
  end)
  --- { paths, at, window = show it, add }
  mp.register_script_message('open', function(text)
    local wish = utils.parse_json(text or '')
    if type(wish) ~= 'table' or type(wish.paths) ~= 'table' then return end
    if wish.window then window.show(true)
    -- A song of the Music app does not take the window of a film.
    elseif state.window then window.hide() end
    local paths = {}
    for _, path in ipairs(wish.paths) do
      if type(path) == 'string' and path ~= '' then paths[#paths + 1] = path end
    end
    engine.open(paths, { at = tonumber(wish.at), only = wish.at ~= nil, add = wish.add == true })
  end)
  mp.register_script_message('show', function() window.show() end)
  publish()
end

return share
