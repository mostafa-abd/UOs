import { registerActions } from '../core/actions.js';
import { $, on } from '../core/dom.js';
import { isDark, onPrefChange, prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { modes } from '../data/catalog.js';
import { nowPlaying } from '../apps/music.js';
import { togglePopover } from './overlays.js';

const pill = (action, value, name, state, icon, active) =>
  `<button class="glass tile wide" ${on(action, value)} aria-pressed="${active}"><i>${symbol(icon, 2.2)}</i><span>${name}<small>${state}</small></span></button>`;
const round = (action, value, name, icon, active) =>
  `<button class="glass tile" ${on(action, value)} aria-label="${name}" title="${name}" ${active == null ? '' : `aria-pressed="${active}"`}>${symbol(icon, 2)}</button>`;
const slider = (key, name, icon) =>
  `<div class="glass tile slider"><label for="cc-${key}">${name}</label><div class="range">${symbol(icon, 2)}<input id="cc-${key}" type="range" min="0" max="100" data-pref="${key}" value="${prefs[key]}" style="--value:${prefs[key]}%">${symbol(icon, 2.8)}</div></div>`;

function player() {
  const { album, playing } = nowPlaying();
  return `<div class="glass tile player"><span class="cover" ${album ? `style="--a:${album.colors[0]};--b:${album.colors[1]}"` : ''}></span><b>${album?.name ?? 'Not Playing'}</b><div>
    <button ${on('music:step', '-1')} aria-label="Previous">${symbol('prev', 1)}</button>
    <button ${on('music:toggle')} aria-label="${playing ? 'Pause' : 'Play'}">${symbol(playing ? 'pause' : 'play', playing ? 3.4 : 1)}</button>
    <button ${on('music:step', '1')} aria-label="Next">${symbol('next', 1)}</button></div></div>`;
}

export function renderControlCenter() {
  if ($('#control-center').hidden) return;
  $('#control-center').innerHTML =
    pill('pref:toggle', 'wifi', 'Wi-Fi', prefs.wifi ? 'Home' : 'Off', 'wifi', prefs.wifi) +
    player() +
    pill(
      'pref:toggle',
      'bluetooth',
      'Bluetooth',
      prefs.bluetooth ? 'On' : 'Off',
      'bluetooth',
      prefs.bluetooth,
    ) +
    pill('settings:open', 'mode', 'Mode', modes[prefs.mode].name, 'star', false) +
    round('mission-control', '', 'Mission Control', 'windows') +
    round('pref:toggle', 'reduceGlass', 'Reduce glass', 'glass', prefs.reduceGlass) +
    round('theme:toggle', '', 'Dark appearance', 'contrast', isDark()) +
    round('lock', '', 'Lock screen', 'lock') +
    pill('pref:toggle', 'focus', 'Focus', prefs.focus ? 'On' : 'Off', 'moon', prefs.focus) +
    slider('brightness', 'Display', 'sun') +
    slider('volume', 'Sound', 'volume');
}

export function initControlCenter() {
  registerActions({
    'control-center': (_, element) =>
      togglePopover('#control-center', element) && renderControlCenter(),
    'pref:toggle': (key) => setPref(key, !prefs[key]),
  });
  onPrefChange((key) => {
    if (key !== 'brightness' && key !== 'volume') renderControlCenter();
  });
}
