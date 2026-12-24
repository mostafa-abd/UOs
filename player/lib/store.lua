--- Files of the player in the home folder: choices, recent files, places in films.
local utils = require 'mp.utils'

local store = {}
local home = os.getenv('HOME') or '/tmp'
store.home = home
store.config = (os.getenv('XDG_CONFIG_HOME') or home .. '/.config') .. '/universal-os/player'
store.state = (os.getenv('XDG_STATE_HOME') or home .. '/.local/state') .. '/universal-os/player'
store.data = (os.getenv('XDG_DATA_HOME') or home .. '/.local/share') .. '/universal-os/player'
--- In memory, gone after the session.
store.brief = (os.getenv('XDG_RUNTIME_DIR') or '/tmp') .. '/universal-os/player'

--- Programs get their arguments one by one. No shell sees them.
function store.run(args, input)
  return mp.command_native({ name = 'subprocess', args = args, playback_only = false, capture_stdout = true, capture_stderr = true, stdin_data = input })
end

function store.start(args, done, options)
  local command = { name = 'subprocess', args = args, playback_only = false, capture_stdout = true, capture_stderr = true }
  for key, value in pairs(options or {}) do command[key] = value end
  return mp.command_native_async(command, function(ok, result) if done then done(ok and result.status == 0, result or {}) end end)
end

function store.prepare()
  local missing = {}
  for _, folder in ipairs({ store.config, store.state .. '/places', store.data, store.brief }) do
    if not utils.file_info(folder) then missing[#missing + 1] = folder end
  end
  if #missing > 0 then store.run({ 'mkdir', '-p', '-m', '700', '--', (table.unpack or unpack)(missing) }) end
end

function store.read(path)
  local file = io.open(path, 'r')
  if not file then return nil end
  local text = file:read('*a')
  file:close()
  return text and utils.parse_json(text)
end

--- The new text first gets a name of its own, so a power cut never leaves half a file.
function store.write(path, value)
  local text = utils.format_json(value)
  local file = text and io.open(path .. '.new', 'w')
  if not file then return false end
  local good = file:write(text, '\n')
  good = file:close() and good
  return good and os.rename(path .. '.new', path) or false
end

function store.exists(path) return utils.file_info(path) ~= nil end

return store
