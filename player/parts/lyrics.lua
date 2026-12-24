--- The words of a song, from a file .lrc beside it or from the song itself.
local app = require 'app'
local store = require 'store'
local words = require 'words'

local lyrics = {}

--- Lines with times: { { time, text }, … }. Without times only the texts.
function lyrics.parse(text)
  local timed, plain, offset = {}, {}, 0
  for line in (text:gsub('^\239\187\191', ''):gsub('\r\n?', '\n') .. '\n'):gmatch('(.-)\n') do
    local rest, times = line, {}
    while true do
      local minutes, seconds, after = rest:match('^%s*%[(%d+):(%d+[%.:]?%d*)%](.*)$')
      if not minutes then break end
      times[#times + 1] = tonumber(minutes) * 60 + (tonumber((seconds:gsub(':', '.'))) or 0)
      rest = after
    end
    local shift = line:match('^%s*%[offset:%s*([+-]?%d+)%s*%]')
    -- Some files have a time for every word.
    rest = rest:gsub('<%d+:%d+[%.:]?%d*>', ''):gsub('^%s+', ''):gsub('%s+$', '')
    if shift then offset = tonumber(shift) / 1000
    elseif #times > 0 then
      for _, time in ipairs(times) do timed[#timed + 1] = { time = time, text = rest } end
    elseif not line:match('^%s*%[%a+:.*%]%s*$') then plain[#plain + 1] = { text = rest } end
  end
  if #timed > 0 then
    for _, line in ipairs(timed) do line.time = math.max(0, line.time - offset) end
    table.sort(timed, function(a, b) return a.time < b.time end)
    return timed, true
  end
  while #plain > 0 and plain[#plain].text == '' do table.remove(plain) end
  while #plain > 0 and plain[1].text == '' do table.remove(plain, 1) end
  return plain, false
end

--- The line that is sung at this time.
function lyrics.at(lines, seconds)
  local found = 0
  for at, line in ipairs(lines) do
    if line.time > seconds + 0.15 then break end
    found = at
  end
  return found
end

--- Whether the bytes are good UTF-8.
function lyrics.is_unicode(text)
  local at = 1
  while at <= #text do
    local first = text:byte(at)
    local more = first < 0x80 and 0 or first >= 0xC2 and first < 0xE0 and 1 or first >= 0xE0 and first < 0xF0 and 2 or first >= 0xF0 and first < 0xF5 and 3
    if not more then return false end
    for next = at + 1, at + more do
      local byte = text:byte(next)
      if not byte or byte < 0x80 or byte > 0xBF then return false end
    end
    at = at + more + 1
  end
  return true
end

--- Arabic and Hebrew lines begin at the right.
function lyrics.from_right(text)
  for letter in text:gmatch('[%z\1-\127\194-\244][\128-\191]*') do
    if letter:match('^[%a]') then return false end
    if letter:match('^[\214-\219]') or letter:match('^\239[\172-\187]') then return true end
  end
  return false
end

function lyrics.find(path, metadata)
  if path and not words.is_address(path) then
    local file = io.open((path:gsub('%.[%w]+$', '')) .. '.lrc', 'rb')
    if file then
      local text = file:read(400000) or ''
      file:close()
      if not lyrics.is_unicode(text) then
        local result = store.run({ 'iconv', '-f', 'cp1256', '-t', 'utf-8', '-c' }, text)
        text = result and result.status == 0 and result.stdout or ''
      end
      local lines, timed = lyrics.parse(text)
      if #lines > 0 then return lines, timed end
    end
  end
  for key, value in pairs(metadata or {}) do
    if key:lower():match('lyrics') and type(value) == 'string' and #value > 3 then
      local lines, timed = lyrics.parse(value)
      if #lines > 0 then return lines, timed end
    end
  end
  return {}, false
end

function lyrics.load()
  local state = app.state
  state.lyrics, state.lyrics_timed = lyrics.find(state.path, state.metadata)
end

return lyrics
