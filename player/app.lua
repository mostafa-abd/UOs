--- What all parts share: the state of the playback, and ways to change it.
local prefs = require 'prefs'

local app = {
  prefs = prefs,
  set_pref = prefs.set,
  -- Without a graphics card everything is drawn by the processor.
  software = os.getenv('UNIVERSAL_OS_GRAPHICS') == 'software',
  state = {
    idle = true, kind = nil, title = '', path = nil, pause = false, position = 0, duration = 0, speed = 1,
    volume = prefs.volume, mute = false, playlist = {}, chapters = {}, tracks = {}, full = false, mini = false,
  },
}

local actions = {}
local shown = {}

--- Fields: id, name, group, keys (the standard ones), run, repeats.
function app.action(action)
  assert(not actions[action.id], action.id)
  actions[action.id] = action
  shown[#shown + 1] = action
end

function app.actions() return shown end
function app.find(id) return actions[id] end

function app.run(id)
  local action = actions[id]
  if not action then return false end
  action.run()
  return true
end

--- The keys of an action, as they are now.
function app.keys(id)
  local own = prefs.keys[id]
  return own or actions[id].keys or {}
end

local listeners = {}
--- Calls `listener` when one of these fields of the state changes.
function app.watch(names, listener)
  for _, name in ipairs(names) do
    listeners[name] = listeners[name] or {}
    table.insert(listeners[name], listener)
  end
end

function app.change(name, value)
  if app.state[name] == value then return end
  app.state[name] = value
  for _, listener in ipairs(listeners[name] or {}) do listener(value, name) end
end

--- For lists, which are new each time.
function app.renew(name, value)
  app.state[name] = nil
  app.change(name, value)
end

return app
