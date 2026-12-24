--- What is typed into the field that has the focus.
local input = require 'input'
local ui = require 'ui'

local field = { now = nil }

local function before(text, at)
  if at <= 0 then return 0 end
  repeat at = at - 1 until at <= 0 or (text:byte(at + 1) or 0) < 0x80 or text:byte(at + 1) >= 0xC0
  return at
end

local function after(text, at)
  if at >= #text then return #text end
  repeat at = at + 1 until at >= #text or text:byte(at + 1) < 0x80 or text:byte(at + 1) >= 0xC0
  return at
end

function field.insert(target, text)
  text = text:gsub('[%c]', '')
  target.text = target.text:sub(1, target.caret) .. text .. target.text:sub(target.caret + 1)
  target.caret = target.caret + #text
end

--- Answers true when the key belongs to the field.
function field.key(target, name, text)
  if name == 'BS' or name == 'Shift+BS' then
    local from = before(target.text, target.caret)
    target.text, target.caret = target.text:sub(1, from) .. target.text:sub(target.caret + 1), from
  elseif name == 'Ctrl+BS' then target.text, target.caret = target.text:sub(target.caret + 1), 0
  elseif name == 'DEL' then target.text = target.text:sub(1, target.caret) .. target.text:sub(after(target.text, target.caret) + 1)
  elseif name == 'LEFT' then target.caret = before(target.text, target.caret)
  elseif name == 'RIGHT' then target.caret = after(target.text, target.caret)
  elseif name == 'HOME' then target.caret = 0
  elseif name == 'END' then target.caret = #target.text
  elseif name == 'Ctrl+v' or name == 'Ctrl+ر' then field.insert(target, mp.get_property('clipboard/text') or '')
  elseif name == 'SPACE' then field.insert(target, ' ')
  elseif text and text ~= '' and not name:match('^Ctrl%+') and not name:match('^Alt%+') and not name:match('^Meta%+') then field.insert(target, text)
  else return false end
  if target.changed then target.changed(target.text) end
  return true
end

--- Gives the keys to a field: { text, caret, hint, enter, changed, focused }. nil takes them away.
function field.focus(target)
  if field.now then field.now.focused = false end
  field.now = target
  if target then
    target.focused = true
    target.caret = target.caret or #target.text
  end
end

table.insert(input.takers, function(name, text)
  local target = field.now
  if not target then return false end
  if name == 'ENTER' or name == 'KP_ENTER' then
    if target.enter then target.enter(target.text) end
  elseif name == 'ESC' or name == 'TAB' then return false
  elseif not field.key(target, name, text) then
    -- Up and down belong to the list below the field.
    return target.other and target.other(name) or false
  end
  ui.dirty()
  return true
end)

return field
