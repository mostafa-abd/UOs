--- How subtitles look, and which are shown.
local app = require 'app'
local engine = require 'engine'
local prefs = require 'prefs'
local words = require 'words'

local subs = {}
local state = app.state

subs.EXTENSIONS = { srt = true, ass = true, ssa = true, sub = true, vtt = true, idx = true, sup = true, smi = true, txt = true, lrc = true }

subs.ENCODINGS = {
  { 'auto', 'Automatic' }, { 'utf-8', 'Unicode (UTF-8)' }, { 'cp1256', 'Arabic (Windows)' }, { 'iso-8859-6', 'Arabic (ISO)' }, { 'cp1252', 'Western' },
  { 'cp1250', 'Central European' }, { 'cp1251', 'Cyrillic' }, { 'cp1253', 'Greek' }, { 'cp1254', 'Turkish' }, { 'cp1255', 'Hebrew' },
  { 'gb18030', 'Chinese (Simplified)' }, { 'big5', 'Chinese (Traditional)' }, { 'shift_jis', 'Japanese' }, { 'cp949', 'Korean' }, { 'cp1258', 'Vietnamese' },
}
subs.COLORS = { '#ffffff', '#ffe14d', '#8fe3ff', '#a6f0a0', '#ffb3c7', '#c9c9ce' }
subs.STYLES = { { 'outline', 'Outline' }, { 'shadow', 'Shadow' }, { 'box', 'Box' } }

--- The place of the subtitles rises while the controls are shown.
local lifted = 100
function subs.lift(place)
  lifted = place
  engine.set('sub-pos', math.min(prefs.sub_place, lifted))
end

local function apply(name)
  if not name or name == 'sub_size' then engine.set('sub-scale', prefs.sub_size / 100) end
  if not name or name == 'sub_place' then engine.set('sub-pos', math.min(prefs.sub_place, lifted)) end
  if not name or name == 'sub_color' then engine.set('sub-color', prefs.sub_color) end
  if not name or name == 'sub_bold' then engine.set('sub-bold', prefs.sub_bold) end
  if not name or name == 'sub_font' then engine.set('sub-font', prefs.sub_font ~= '' and prefs.sub_font or 'sans-serif') end
  if not name or name == 'sub_force' then
    engine.set('sub-ass-override', prefs.sub_force and 'force' or 'scale')
    engine.set('secondary-sub-ass-override', 'strip')
  end
  if not name or name == 'sub_style' then
    local style = prefs.sub_style
    engine.set('sub-border-style', style == 'box' and 'background-box' or 'outline-and-shadow')
    engine.set('sub-outline-size', style == 'outline' and 2.2 or style == 'shadow' and 0.6 or 0)
    engine.set('sub-shadow-offset', style == 'box' and 5 or style == 'shadow' and 2.2 or 0.6)
    engine.set('sub-back-color', style == 'box' and '#000000/0.6' or '#000000/0.75')
  end
  if name == 'sub_encoding' then
    engine.set('sub-codepage', prefs.sub_encoding == 'auto' and 'auto' or '+' .. prefs.sub_encoding)
    -- Files that are open are read again.
    for _, track in ipairs(state.tracks) do
      if track.type == 'sub' and track.external then mp.commandv('sub-reload', track.id) end
    end
  end
end

local LANGUAGES = { ar = 'Arabic', ara = 'Arabic', en = 'English', eng = 'English', fr = 'French', fre = 'French', fra = 'French', de = 'German', ger = 'German', deu = 'German',
  es = 'Spanish', spa = 'Spanish', it = 'Italian', ita = 'Italian', tr = 'Turkish', tur = 'Turkish', ru = 'Russian', rus = 'Russian', ja = 'Japanese', jpn = 'Japanese',
  ko = 'Korean', kor = 'Korean', zh = 'Chinese', chi = 'Chinese', zho = 'Chinese', pt = 'Portuguese', por = 'Portuguese', nl = 'Dutch', dut = 'Dutch', nld = 'Dutch',
  fa = 'Persian', per = 'Persian', fas = 'Persian', ur = 'Urdu', urd = 'Urdu', he = 'Hebrew', heb = 'Hebrew', hi = 'Hindi', hin = 'Hindi', pl = 'Polish', pol = 'Polish',
  sv = 'Swedish', swe = 'Swedish', el = 'Greek', gre = 'Greek', ell = 'Greek', id = 'Indonesian', ind = 'Indonesian', cs = 'Czech', cze = 'Czech', ces = 'Czech' }

--- "English · Commentary", or "Track 2" when nothing is known.
function subs.track_name(track)
  local parts = {}
  if track.lang then parts[1] = LANGUAGES[track.lang:lower():match('^%a+') or ''] or track.lang:upper() end
  if track.title and track.title ~= '' and track.title ~= parts[1] then
    parts[#parts + 1] = track.external and words.name(track.title, true) or track.title
  end
  if #parts == 0 then parts[1] = 'Track ' .. (track.id or 1) end
  if track.type == 'audio' and (track['demux-channel-count'] or 0) > 2 then parts[#parts + 1] = track['demux-channel-count'] .. ' channels' end
  if track.forced then parts[#parts + 1] = 'forced' end
  return table.concat(parts, ' · ')
end

function subs.of(kind)
  local list = {}
  for _, track in ipairs(state.tracks) do
    if track.type == kind and not track.albumart then list[#list + 1] = track end
  end
  return list
end

function subs.choose(id)
  engine.set('sid', id or 'no')
  state.chosen_subtitle = id or 0
end

function subs.choose_second(id) engine.set('secondary-sid', id or 'no') end

function subs.choose_sound(id)
  engine.set('aid', id or 'no')
  state.chosen_audio = id
end

--- Goes through the subtitles and "off".
function subs.next()
  local list, at = subs.of('sub'), 0
  if #list == 0 then return app.say('This film has no subtitles', { symbol = 'subtitles' }) end
  for index, track in ipairs(list) do
    if track.selected and track['main-selection'] == 0 then at = index end
  end
  local track = list[at + 1]
  subs.choose(track and track.id)
  app.say(track and subs.track_name(track) or 'Subtitles are off', { symbol = 'subtitles' })
end

function subs.next_sound()
  local list, at = subs.of('audio'), 0
  if #list < 2 then return app.say('There is one sound track', { symbol = 'volume' }) end
  for index, track in ipairs(list) do
    if track.selected then at = index end
  end
  local track = list[at % #list + 1]
  subs.choose_sound(track.id)
  app.say(subs.track_name(track), { symbol = 'volume' })
end

function subs.add(path)
  mp.commandv('sub-add', path, 'select')
  app.say('Subtitles: ' .. words.name(path, true), { symbol = 'subtitles', seconds = 2 })
end

function subs.delay(seconds)
  seconds = math.floor(seconds * 10 + 0.5) / 10
  engine.set('sub-delay', seconds)
  app.say(seconds == 0 and 'Subtitles on time' or ('Subtitles %.1f s %s'):format(math.abs(seconds), seconds > 0 and 'later' or 'earlier'), { symbol = 'subtitles' })
end

--- What to search for on the page of subtitles.
function subs.search_words()
  local name = words.name(state.path and not words.is_address(state.path) and state.path or state.title or '')
  name = name:gsub('[%._%[%]%(%)]+', ' '):gsub('%s+[12]?%d%d%dp.*$', ''):gsub('%s+[xX]26[45].*$', ''):gsub('%s+', ' ')
  return (name:gsub('^%s+', ''):gsub('%s+$', ''))
end

function subs.start()
  if prefs.sub_encoding ~= 'auto' then engine.set('sub-codepage', '+' .. prefs.sub_encoding) end
  apply()
  prefs.on_change(function(name)
    if name:match('^sub_') then apply(name) end
  end)
end

return subs
