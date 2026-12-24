--- What the window shows before a film is open: a way to open one, and those of the last days.
local app = require 'app'
local draw = require 'draw'
local engine = require 'engine'
local history = require 'history'
local menu = require 'menu'
local store = require 'store'
local ui = require 'ui'
local words = require 'words'

local home = {}
local scroll = { y = 0 }

local function there(entry) return words.is_address(entry.path) or store.exists(entry.path) end

local list
--- Files that are gone are left out.
function home.renew()
  list = {}
  for _, entry in ipairs(history.all()) do
    if #list < 24 and there(entry) then list[#list + 1] = entry end
  end
  if ui.is_open('home') then ui.dirty('home') end
end

local function ago(date)
  local days = math.floor((os.time() - (date or 0)) / 86400)
  return days < 1 and 'Today' or days < 2 and 'Yesterday' or days < 7 and days .. ' days ago' or os.date('%d %b', date)
end

local function recent(c, x, y, w, h)
  c:text(x, y + 8, 'Recent', { size = 12, weight = 650, opacity = 0.6 })
  c:scroll('recent', x - 8, y + 26, w + 16, h - 26, scroll, function(inside)
    for at, entry in ipairs(list) do
      local top, id = (at - 1) * 46, 'recent' .. at
      if top + 46 > scroll.y and top < scroll.y + h then
        if inside:hovers(id) then inside:box(x - 8, top, w + 10, 44, 9, { fill = '#ffffff', opacity = 0.08 }) end
        inside:box(x, top + 6, 32, 32, 8, { fill = entry.kind == 'music' and '#ff375f' or '#0a84ff', opacity = 0.9 })
        inside:symbol(words.is_address(entry.path) and 'web' or entry.kind == 'music' and 'note' or 'film', x + 16, top + 22, 17)
        inside:text(x + 44, top + 14, entry.title and entry.title ~= '' and entry.title or words.name(entry.path), { size = 13, weight = 550, room = w - 60 })
        local place = history.place(entry.path)
        local note = ago(entry.date)
        if place and entry.duration then
          note = words.clock(entry.duration - place) .. ' left'
          inside:box(x + 44, top + 29, 64, 3, 1.5, { fill = '#ffffff', opacity = 0.2 })
          inside:box(x + 44, top + 29, 64 * place / entry.duration, 3, 1.5, { fill = '#ffffff', opacity = 0.85 })
        end
        inside:text(x + 44 + (place and 74 or 0), top + 31, note, { size = 11, opacity = 0.5 })
        inside:hit(id, x - 8, top, w + 10, 46, {
          click = function() engine.open({ entry.path }) end,
          right = function(left, below)
            menu.show({
              { label = 'Open', act = function() engine.open({ entry.path }) end },
              { label = 'Open from the Start', act = function() engine.open({ entry.path }, { from_start = true }) end },
              { line = true },
              { label = 'Remove from Recent', act = function()
                history.remove(entry.path)
                home.renew()
              end },
            }, left, below)
          end,
        })
      end
    end
    return #list * 46
  end)
end

ui.layer('home', { z = 5, draw = function(c)
  if not list then home.renew() end
  c:box(0, 0, ui.w, ui.h, 0, { fill = '#17171a' })
  c:box(ui.w * 0.05, -ui.h * 0.55, ui.w * 0.7, ui.h * 0.8, 120, { fill = '#2b3f6b', opacity = 0.35, blur = 60 })
  local has = #list > 0 and ui.w > 620
  local left = has and 300 or ui.w
  local x, y = left / 2, ui.h / 2 - 78
  c:box(x - 36, y - 34, 72, 72, 18, { fill = '#0a84ff', edge = '#ffffff', edge_opacity = 0.25 })
  c:symbol('play', x + 2, y + 2, 36)
  c:text(x, y + 66, 'Player', { size = 20, weight = 700, align = 5 })
  c:text(x, y + 90, 'Films and music of every kind', { size = 12.5, align = 5, opacity = 0.55, room = left - 20 })
  c:label('open', 'Open a File…', x - 76, y + 116, function() app.run('open') end, { main = true, w = 152, h = 32, size = 13 })
  c:label('address', 'Open an Address…', x - 76, y + 156, function() app.run('open-address') end, { w = 152, h = 32, size = 13 })
  c:text(x, ui.h - 22, 'Or drop files here', { size = 11, align = 5, opacity = 0.38 })
  if has then
    c:box(left, 44, 1, ui.h - 68, 0, { fill = '#ffffff', opacity = 0.08 })
    recent(c, left + 28, 48, ui.w - left - 56, ui.h - 66)
  end
  c:button('settings', 'cog', ui.w - 24, 20, function() app.run('settings') end, { size = 16, box = 28, tip = 'Settings', opacity = 0.7 })
end })

app.watch({ 'idle' }, function(idle)
  if idle then home.renew() end
end)

return home
