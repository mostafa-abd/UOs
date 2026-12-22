import { registerActions } from '../core/actions.js';
import { $, $$, on } from '../core/dom.js';
import { isDark, onPrefChange, prefs, setPref } from '../core/prefs.js';
import { symbol } from '../art/icons.js';
import { addLens } from '../art/refraction.js';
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
  // Only the first drawing after opening may animate.
  $('#control-center').classList.toggle('settled', $('#control-center').childElementCount > 0);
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
    round('pref:toggle', 'stageManager', 'Stage Manager', 'stage', prefs.stageManager) +
    round('mission-control', '', 'Mission Control', 'windows') +
    round('theme:toggle', '', 'Dark appearance', 'contrast', isDark()) +
    round('lock', '', 'Lock screen', 'lock') +
    pill('pref:toggle', 'focus', 'Focus', prefs.focus ? 'On' : 'Off', 'moon', prefs.focus) +
    slider('brightness', 'Display', 'sun') +
    slider('volume', 'Sound', 'volume');
  $$('#control-center .tile').forEach((tile) => addLens(tile, 9));
}

export function initControlCenter() {
  registerActions({
    'control-center': (_, element) => {
      if ($('#control-center').hidden) $('#control-center').innerHTML = '';
      if (togglePopover('#control-center', element)) renderControlCenter();
    },
    'pref:toggle': (key) => setPref(key, !prefs[key]),
  });
  onPrefChange((key) => {
    if (key !== 'brightness' && key !== 'volume') renderControlCenter();
  });
}
