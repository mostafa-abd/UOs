--- Folders of the user and of disks, and what in them can be played.
local store = require 'store'
local utils = require 'mp.utils'
local words = require 'words'

local places = {}

local function set(text)
  local all = {}
  for word in text:gmatch('%S+') do all[word] = true end
  return all
end

places.VIDEO = set '3g2 3gp asf avi divx dv f4v flv h264 h265 hevc ivf m1v m2ts m2v m4v mjpeg mkv mov mp4 mpeg mpg mts mxf nut ogm ogv qt rm rmvb ts vob vp8 vp9 webm wmv y4m iso'
places.SOUND = set 'aac ac3 aif aiff alac amr ape au caf dts eac3 flac m4a m4b mid mka mp2 mp3 mpc oga ogg opus ra spx tak tta wav weba wma wv'
places.LIST = set 'm3u m3u8 pls cue xspf'

function places.end_of(name) return (name:match('%.([%w]+)$') or ''):lower() end

--- "video", "sound", "list", "subtitles" or nil.
function places.kind(name, with_subtitles)
  local last = places.end_of(name)
  if places.VIDEO[last] then return 'video' end
  if places.SOUND[last] then return 'sound' end
  if places.LIST[last] then return 'list' end
  if with_subtitles and with_subtitles[last] then return 'subtitles' end
end

local folders
--- The name of a folder as the system has it, for example VIDEOS.
function places.folder(name)
  if not folders then
    folders = {}
    local file = io.open((os.getenv('XDG_CONFIG_HOME') or store.home .. '/.config') .. '/user-dirs.dirs', 'r')
    if file then
      for line in file:lines() do
        local key, value = line:match('^XDG_(%u+)_DIR="(.-)"')
        if key then folders[key] = value:gsub('^%$HOME', function() return store.home end) end
      end
      file:close()
    end
  end
  local usual = { VIDEOS = 'Videos', MUSIC = 'Music', PICTURES = 'Pictures', DOWNLOAD = 'Downloads', DESKTOP = 'Desktop' }
  return folders[name] or store.home .. '/' .. usual[name]
end

--- The places at the left of the window for opening: { name, path, symbol }.
function places.list()
  local list = {}
  local function add(name, path, symbol)
    local info = utils.file_info(path)
    if info and info.is_dir then list[#list + 1] = { name = name, path = path, symbol = symbol } end
  end
  add('Movies', places.folder('VIDEOS'), 'film')
  add('Music', places.folder('MUSIC'), 'note')
  add('Downloads', places.folder('DOWNLOAD'), 'download')
  add('Desktop', places.folder('DESKTOP'), 'desktop')
  add('Home', store.home, 'home')
  local user = os.getenv('USER') or ''
  for _, root in ipairs({ '/media/' .. user, '/run/media/' .. user, '/media' }) do
    for _, name in ipairs(utils.readdir(root, 'dirs') or {}) do
      if root ~= '/media' or name ~= user then add(name, root .. '/' .. name, 'drive') end
    end
  end
  return list
end

--- Folders first, then files that `wanted` accepts, both as people sort them.
function places.read(path, wanted)
  local folders_here, files = {}, {}
  for _, name in ipairs(utils.readdir(path, 'dirs') or {}) do
    if name:sub(1, 1) ~= '.' then folders_here[#folders_here + 1] = { name = name, path = path:gsub('/$', '') .. '/' .. name, folder = true } end
  end
  for _, name in ipairs(utils.readdir(path, 'files') or {}) do
    local kind = name:sub(1, 1) ~= '.' and wanted(name)
    if kind then files[#files + 1] = { name = name, path = path:gsub('/$', '') .. '/' .. name, kind = kind } end
  end
  local function sorted(a, b) return words.before(a.name, b.name) end
  table.sort(folders_here, sorted)
  table.sort(files, sorted)
  for _, file in ipairs(files) do folders_here[#folders_here + 1] = file end
  return folders_here
end

function places.parent(path)
  local parent = path:gsub('/+$', ''):match('^(.*)/[^/]+$')
  return parent and parent ~= '' and parent or '/'
end

--- A free name for a new file: "Name", then "Name 2".
function places.free(folder, name, last)
  if not utils.file_info(folder) then store.run({ 'mkdir', '-p', '--', folder }) end
  name = name:gsub('[/%c]', ' '):sub(1, 120)
  local path, count = ('%s/%s.%s'):format(folder, name, last), 1
  while utils.file_info(path) do
    count = count + 1
    path = ('%s/%s %d.%s'):format(folder, name, count, last)
  end
  return path
end

return places
