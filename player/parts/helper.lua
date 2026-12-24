--- yt-dlp finds the film on a web page. It changes every few weeks, because the pages do, so it is not a
--- part of the system. The user can fetch it: from its makers, checked against their list of checksums.
local store = require 'store'
local ui = require 'ui'

local helper = { path = store.data .. '/yt-dlp' }
local FROM = 'https://github.com/yt-dlp/yt-dlp/releases/latest/download/'
local busy, failed, version = false, nil, nil

function helper.is_there() return store.exists(helper.path) end

local function look()
  if version or not helper.is_there() then return end
  version = ''
  store.start({ helper.path, '--version' }, function(ok, result)
    version = ok and result.stdout:match('%S+') or ''
    ui.dirty()
  end)
end

--- The checksum of one file in a list "hash  name".
function helper.sum_of(list, name)
  for line in list:gmatch('[^\n]+') do
    local sum, file = line:match('^(%x+)%s+%*?(%S+)%s*$')
    if file == name and #sum == 64 then return sum:lower() end
  end
end

local function finish(reason)
  busy, failed = false, reason
  os.remove(helper.path .. '.new')
  version = nil
  look()
  ui.dirty()
end

function helper.fetch()
  if busy then return end
  busy, failed = true, nil
  ui.dirty()
  local curl = { 'curl', '--proto', '=https', '--proto-redir', '=https', '-fsSL', '--max-time', '120', '--max-filesize', '40000000' }
  local function with(...)
    local args = {}
    for _, word in ipairs(curl) do args[#args + 1] = word end
    for _, word in ipairs({ ... }) do args[#args + 1] = word end
    return args
  end
  store.start(with(FROM .. 'SHA2-256SUMS'), function(ok, sums)
    local wanted = ok and helper.sum_of(sums.stdout, 'yt-dlp')
    if not wanted then return finish('No connection to its makers') end
    store.start(with('-o', helper.path .. '.new', FROM .. 'yt-dlp'), function(got)
      if not got then return finish('The download stopped') end
      store.start({ 'sha256sum', '--', helper.path .. '.new' }, function(_, result)
        if (result.stdout or ''):match('^%x+') ~= wanted then return finish('The file is not the right one, so it was removed') end
        store.start({ 'chmod', '755', '--', helper.path .. '.new' }, function()
          os.rename(helper.path .. '.new', helper.path)
          finish(nil)
        end)
      end)
    end)
  end)
end

--- { text, button, act, busy } for the settings.
function helper.status()
  look()
  if busy then return { text = 'Fetching yt-dlp…', button = 'Fetching…', act = helper.fetch, busy = true } end
  if failed then return { text = failed .. '.', button = 'Try Again', act = helper.fetch } end
  if helper.is_there() then return { text = 'yt-dlp ' .. (version or '') .. ' finds the film on a page.', button = 'Update', act = helper.fetch } end
  return { text = 'Pages such as YouTube need the free program yt-dlp (3 MB).', button = 'Get yt-dlp', act = helper.fetch }
end

return helper
