--- Small texts: times, names, sizes.
local words = {}

--- 3725 becomes "1:02:05".
function words.clock(seconds)
  if not seconds or seconds ~= seconds or seconds == math.huge then return '0:00' end
  local whole = math.floor(math.abs(seconds) + 0.0001)
  local hours, minutes, rest = math.floor(whole / 3600), math.floor(whole / 60) % 60, whole % 60
  local text = hours > 0 and ('%d:%02d:%02d'):format(hours, minutes, rest) or ('%d:%02d'):format(minutes, rest)
  return seconds <= -1 and '-' .. text or text
end

--- "1:02:05", "2:05" or "125" in seconds, or nil.
function words.seconds(text)
  local sum, parts = 0, 0
  if not text:match('^%s*[%d:%.]+%s*$') then return nil end
  for part in text:gmatch('[^:%s]+') do
    local number = tonumber(part)
    if not number then return nil end
    sum, parts = sum * 60 + number, parts + 1
  end
  return parts > 0 and parts <= 3 and sum or nil
end

--- The last part of a path or an address, without its end.
function words.name(path, keep_end)
  if path:match('^%a[%w+.-]*://') then
    local host, rest = path:match('^%a[%w+.-]*://([^/?#]*)/?([^?#]*)')
    local last = (rest or ''):match('([^/]+)/?$')
    local name = last and last ~= '' and last or host
    return (name:gsub('%%(%x%x)', function(hex) return string.char(tonumber(hex, 16)) end))
  end
  local name = path:gsub('/+$', ''):match('([^/]+)$') or path
  if keep_end then return name end
  return (name:gsub('^(.+)%.[%w]+$', '%1'))
end

function words.is_address(path) return path:match('^%a[%w+.-]+://') ~= nil end

--- 1536000 bytes become "1.5 MB".
function words.bytes(bytes)
  local units = { 'bytes', 'KB', 'MB', 'GB', 'TB' }
  local at = 1
  while bytes >= 999.5 and at < #units do bytes, at = bytes / 1000, at + 1 end
  return ((bytes < 10 and at > 2) and '%.1f %s' or '%.0f %s'):format(bytes, units[at])
end

--- 0.5 becomes "0.5", and 1.0 becomes "1".
function words.number(value, digits)
  local text = ('%.' .. (digits or 2) .. 'f'):format(value)
  if text:find('%.') then text = text:gsub('0+$', ''):gsub('%.$', '') end
  return text == '-0' and '0' or text
end

--- Compares names as people do: "Part 2" comes before "Part 10".
function words.before(a, b)
  local function parts(text)
    local list = {}
    for digits, others in text:lower():gmatch('(%d*)([^%d]*)') do
      if digits ~= '' then list[#list + 1] = tonumber(digits) end
      if others ~= '' then list[#list + 1] = others end
    end
    return list
  end
  local left, right = parts(a), parts(b)
  for at = 1, math.max(#left, #right) do
    local x, y = left[at], right[at]
    if x == nil then return true end
    if y == nil then return false end
    if x ~= y then
      if type(x) == type(y) then return x < y end
      return type(x) == 'number'
    end
  end
  return a < b
end

--- At most so many bytes, and never half a letter.
function words.cut(text, most)
  if #text <= most then return text end
  while most > 0 and text:byte(most + 1) >= 128 and text:byte(most + 1) < 192 do most = most - 1 end
  return text:sub(1, most)
end

return words
