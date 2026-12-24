--- Keys and the pointer. A key does what its action says, unless a menu or a field wants it.
local app = require 'app'
local prefs = require 'prefs'
local ui = require 'ui'

local input = {}
--- A function (name, text) that gets all keys first. It answers true when it took the key.
input.takers = {}

--- With Arabic letters on the keyboard the same places do the same.
local ARABIC = {
  q = 'ض', w = 'ص', e = 'ث', r = 'ق', t = 'ف', y = 'غ', u = 'ع', i = 'ه', o = 'خ', p = 'ح', ['['] = 'ج', [']'] = 'د',
  a = 'ش', s = 'س', d = 'ي', f = 'ب', g = 'ل', h = 'ا', j = 'ت', k = 'ن', l = 'م',
  z = 'ئ', x = 'ء', c = 'ؤ', v = 'ر', n = 'ى', m = 'ة', [','] = 'و', ['.'] = 'ز',
}
input.ARABIC = ARABIC

function input.twin(key)
  local before, letter = key:match('^(.*%+)(.)$')
  if not before then before, letter = '', key end
  return ARABIC[letter] and before .. ARABIC[letter] or nil
end

--- "Ctrl+LEFT" as people write it.
local NAMES = { SPACE = 'Space', LEFT = '←', RIGHT = '→', UP = '↑', DOWN = '↓', PGUP = 'Page Up', PGDWN = 'Page Down', ENTER = 'Enter', BS = 'Backspace', HOME = 'Home', END = 'End', DEL = 'Delete', ESC = 'Esc', TAB = 'Tab', INS = 'Insert', Meta = 'Super' }
function input.label(key)
  local parts = {}
  local rest = key
  while true do
    local before, after = rest:match('^(%a+)%+(.+)$')
    if not before then break end
    parts[#parts + 1] = NAMES[before] or before
    rest = after
  end
  parts[#parts + 1] = NAMES[rest] or (#rest == 1 and rest:upper()) or rest
  return table.concat(parts, ' ')
end

--- The first key of an action for menus.
function input.first(id)
  local key = app.keys(id)[1]
  return key and input.label(key) or nil
end

--- Answers the action that has this key, or nil.
function input.owner(key)
  for _, action in ipairs(app.actions()) do
    for _, own in ipairs(app.keys(action.id)) do
      if own == key then return action end
    end
  end
end

local function offer(event)
  for at = #input.takers, 1, -1 do
    if input.takers[at](event.key_name or '', event.key_text) then return true end
  end
  return false
end

local bound = {}
--- What each key does, by the name of the key.
local runs = {}
local function bind(key, name, run)
  bound[#bound + 1] = name
  mp.add_forced_key_binding(key, name, run, { complex = true, repeatable = true })
end

function input.bind()
  for _, name in ipairs(bound) do mp.remove_key_binding(name) end
  bound, runs = {}, {}
  for _, action in ipairs(app.actions()) do
    for at, key in ipairs(app.keys(action.id)) do
      local function run(event)
        if event.event == 'up' or event.is_mouse then return end
        if offer(event) then return end
        if event.event == 'repeat' and not action.repeats then return end
        action.run()
      end
      for _, name in ipairs({ key, input.twin(key) }) do
        if not runs[name] then
          runs[name] = run
          bind(name, ('%s:%d:%s'):format(action.id, at, name == key and '' or 'twin'), run)
        end
      end
    end
  end
  -- The dock, the menu bar and Super Q end the window with this one.
  bind('CLOSE_WIN', 'close-window', function(event)
    if event.event ~= 'up' then app.run('close') end
  end)
  -- The rest of the keys, for fields and menus. mpv asks ANY_UNICODE before the key of a letter, so letters
  -- find their action here.
  for _, key in ipairs({ 'ESC', 'TAB', 'ENTER', 'KP_ENTER', 'BS', 'DEL', 'LEFT', 'RIGHT', 'UP', 'DOWN', 'HOME', 'END', 'PGUP', 'PGDWN', 'Ctrl+v', 'Ctrl+a', 'Ctrl+BS', 'UNMAPPED', 'ANY_UNICODE' }) do
    if not runs[key] then
      bind(key, 'free:' .. key, function(event)
        local run = runs[event.key_name]
        if run then run(event) elseif event.event ~= 'up' then offer(event) end
      end)
    end
  end
end

--- Gives an action other keys. A key belongs to one action, so another loses it.
function input.set_keys(id, keys)
  local all = {}
  for name, list in pairs(prefs.keys) do all[name] = list end
  for _, key in ipairs(keys) do
    local other = input.owner(key)
    if other and other.id ~= id then
      local left = {}
      for _, own in ipairs(app.keys(other.id)) do
        if own ~= key then left[#left + 1] = own end
      end
      all[other.id] = left
    end
  end
  all[id] = keys
  prefs.set('keys', all)
  input.bind()
end

function input.reset_keys()
  prefs.set('keys', {})
  input.bind()
end

--- options: { click = one click on the picture, double, right, wheel }
function input.pointer(options)
  mp.observe_property('mouse-pos', 'native', function(_, pos)
    if not pos then return end
    ui.move(pos.x, pos.y, pos.hover)
    options.moved(pos.hover)
  end)
  local waiting
  for with, name in pairs({ none = 'MBTN_LEFT', ctrl = 'Ctrl+MBTN_LEFT', shift = 'Shift+MBTN_LEFT' }) do
    mp.add_forced_key_binding(name, 'left:' .. with, function(event)
      if event.event == 'down' then
        ui.with = with
        ui.down()
      elseif event.event == 'up' or event.event == 'press' then
        if ui.up() then
          -- A second click soon after makes it a double click.
          if waiting then waiting:kill() end
          waiting = mp.add_timeout(0.28, function()
            waiting = nil
            options.click()
          end)
        end
      end
    end, { complex = true })
  end
  mp.add_forced_key_binding('MBTN_LEFT_DBL', 'double', function()
    if waiting then
      waiting:kill()
      waiting = nil
    end
    if not ui.find(ui.x, ui.y) then options.double() end
  end)
  mp.add_forced_key_binding('MBTN_RIGHT', 'right', function(event)
    if event.event == 'down' then options.right(ui.x, ui.y) end
  end, { complex = true })
  for name, steps in pairs({ WHEEL_UP = 1, WHEEL_DOWN = -1 }) do
    mp.add_forced_key_binding(name, name, function(event)
      if event.event ~= 'up' and not ui.wheel(steps * (event.scale or 1)) then options.wheel(steps * (event.scale or 1)) end
    end, { complex = true })
  end
  for name, steps in pairs({ WHEEL_LEFT = -1, WHEEL_RIGHT = 1 }) do
    mp.add_forced_key_binding(name, name, function(event)
      if event.event ~= 'up' then options.sideways(steps * (event.scale or 1)) end
    end, { complex = true })
  end
  mp.add_forced_key_binding('Ctrl+WHEEL_UP', 'zoom-wheel-in', function() app.run('zoom-in') end)
  mp.add_forced_key_binding('Ctrl+WHEEL_DOWN', 'zoom-wheel-out', function() app.run('zoom-out') end)
end

return input
