--- The song that plays: its name, who made it, and its words.
local app = require 'app'
local lyrics = require 'lyrics'
local stage = require 'stage'
local ui = require 'ui'
local words = require 'words'

local now = { scroll = 0 }
local state = app.state

--- Where the picture of the song is in the window, and its scale.
local function room()
  local size = state.room
  if not size or size.w < 1 then return 0, 0, 1 end
  return size.x, size.y, size.w / stage.W
end

local function lines_of(text, size, w)
  local draw = require 'draw'
  local lines, line = {}, ''
  for word in text:gmatch('%S+') do
    local longer = line == '' and word or line .. ' ' .. word
    if line ~= '' and draw.width(longer, size) > w then
      lines[#lines + 1], line = line, word
    else
      line = longer
    end
  end
  lines[#lines + 1] = line
  return lines
end

ui.layer('now', { z = 6, draw = function(c)
  local x, y, s = room()
  local tags = {}
  for key, value in pairs(state.metadata or {}) do tags[key:lower()] = value end
  local cover = stage.COVER
  if not state.cover then
    local left, top, size = x + cover.x * s, y + cover.y * s, cover.size * s
    c:box(left, top + 8 * s, size, size, 14 * s, { fill = '#000000', opacity = 0.35, blur = 16 })
    c:box(left, top, size, size, 14 * s, { fill = '#ffffff', opacity = 0.13, edge = '#ffffff', edge_opacity = 0.18 })
    c:symbol('note', left + size / 2, top + size / 2, 110 * s, { opacity = 0.85 })
  end
  local left, w = x + (cover.x + cover.size + 40) * s, (stage.W - cover.x - cover.size - 40 - 36) * s
  local lines = state.lyrics or {}
  local with = #lines > 0
  local top = y + (with and 82 or 156) * s
  local function put(text, size, weight, opacity)
    if not text or text == '' then return end
    local right = lyrics.from_right(text)
    c:text(right and left + w or left, top, text, { size = size * s, weight = weight, opacity = opacity, align = right and 6 or 4, room = w })
    top = top + size * 1.5 * s
  end
  local title = lines_of(state.title or '', 23 * s, w)
  put(title[1], 23, 700, 1)
  if title[2] then put(title[2] .. (title[3] and '…' or ''), 23, 700, 1) end
  put(tags.artist or tags.album_artist, 15, 500, 0.8)
  put(tags.album, 13, 450, 0.55)
  if not with then return end
  top = top + 6 * s
  local bottom = y + (cover.y + cover.size) * s
  c:clipped(left - 4, top, w + 8, bottom - top, function()
    if state.lyrics_timed then
      local at = now.line or 0
      local height = 27 * s
      local middle = top + (bottom - top) * 0.36
      for index = math.max(1, at - 3), math.min(#lines, at + 7) do
        local text, on = lines[index].text, index == at
        local right = lyrics.from_right(text)
        c:text(right and left + w or left, middle + (index - math.max(at, 1)) * height, text == '' and '♪' or text, {
          size = (on and 16 or 14) * s, weight = on and 680 or 500, opacity = on and 1 or index < at and 0.3 or 0.48, align = right and 6 or 4, room = w })
      end
    else
      local height = 21 * s
      now.scroll = math.max(0, math.min(now.scroll, math.max(0, #lines * height - (bottom - top) + 10)))
      for index, line in ipairs(lines) do
        local place = top + 10 + (index - 0.5) * height - now.scroll
        if place > top - 20 and place < bottom + 20 then
          local right = lyrics.from_right(line.text)
          c:text(right and left + w or left, place, line.text, { size = 13 * s, opacity = 0.75, align = right and 6 or 4, room = w })
        end
      end
    end
  end)
  c:hit('words', left - 4, top, w + 8, bottom - top, { wheel = not state.lyrics_timed and function(steps)
    now.scroll = now.scroll - steps * 40
    ui.dirty('now')
  end or nil })
end })

--- Follows the words while the song plays.
function now.follow()
  if not state.lyrics_timed then return end
  local at = lyrics.at(state.lyrics, state.position)
  if at ~= now.line then
    now.line = at
    ui.dirty('now')
  end
end

app.watch({ 'loaded' }, function()
  now.line, now.scroll = 0, 0
  if state.kind == 'music' then lyrics.load() else state.lyrics = {} end
end)

return now
