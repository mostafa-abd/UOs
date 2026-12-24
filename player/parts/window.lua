--- The window: its size, the small one on top, and what happens when it closes.
local app = require 'app'
local engine = require 'engine'
local stage = require 'stage'
local store = require 'store'
local ui = require 'ui'

local window = {}
local state = app.state

--- Only labwc can lift a window above the others or move it. It listens to keys that no keyboard has.
--- See rc.xml.
local KEYS = { top = 'XF86Launch8', corner = 'XF86Launch7', middle = 'XF86Launch6' }
local function ask(what, done) store.start({ 'wtype', '-k', KEYS[what] }, done) end

function window.on_top(value)
  if value == nil then value = not state.on_top end
  if value == (state.on_top or false) then return end
  ask('top', function(ok)
    if ok then app.change('on_top', value) end
  end)
end

--- 0.5, 1 or 2 times the size of the film.
function window.scale(value)
  if state.full then engine.set('fullscreen', false) end
  engine.set('current-window-scale', value)
  app.say(('%d%%'):format(value * 100), { symbol = 'large' })
end

local MINI = 380
function window.mini()
  if state.idle then return end
  if state.mini then
    app.change('mini', false)
    engine.set('current-window-scale', state.scale_before or 1)
    if not state.was_on_top then window.on_top(false) end
    mp.add_timeout(0.25, function() ask('middle') end)
    return
  end
  local function shrink()
    local params = mp.get_property_native('video-out-params') or {}
    local width = params.dw or 960
    state.scale_before, state.was_on_top = mp.get_property_number('current-window-scale'), state.on_top
    app.change('mini', true)
    window.close_panes()
    engine.set('current-window-scale', MINI * ui.unit / width)
    window.on_top(true)
    -- The new size has to arrive first.
    mp.add_timeout(0.3, function() ask('corner') end)
  end
  if state.full then
    engine.set('fullscreen', false)
    mp.add_timeout(0.35, shrink)
  else
    shrink()
  end
end

--- Music goes on without a window. A film ends with it.
function window.close()
  if state.kind == 'music' and not state.idle and not state.pause then
    window.hide()
    stage.renew()
  else
    mp.command('quit')
  end
end

--- What plays next has no picture.
function window.hide()
  state.window = false
  engine.set('fullscreen', false)
  engine.set('force-window', false)
  state.on_top = false
  app.change('mini', false)
  app.renew('shown', false)
end

--- The window comes, or comes to the front. With `soon` it waits a moment for the film, whose size it gets,
--- so that labwc puts it into the middle.
local coming
local function force()
  if coming then coming:kill() end
  coming = nil
  if state.window then engine.set('force-window', true) end
end
function window.show(soon)
  if state.window then
    engine.set('window-minimized', false)
    return
  end
  state.window = true
  if soon == true then coming = mp.add_timeout(1.5, force) else force() end
  app.renew('shown', true)
  stage.renew()
end
mp.register_event('file-loaded', function() if coming then force() end end)

--- Filled by main.lua: closes panes, menus and sheets.
function window.close_panes() end

--- Nothing plays and there is no window: after ten minutes the player makes room.
local quiet_since = mp.get_time()
mp.add_periodic_timer(30, function()
  if state.window or not (state.pause or state.idle) then
    quiet_since = mp.get_time()
  elseif mp.get_time() - quiet_since > 600 then
    mp.command('quit')
  end
end)

return window
