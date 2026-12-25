import { registerActions } from '../core/actions.js';
import { $, $$, esc, on } from '../core/dom.js';
import { isDark, onPrefChange, prefs, setPref } from '../core/prefs.js';
import { refreshStatus, status, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { addLens } from '../art/refraction.js';
import { modes } from '../data/catalog.js';
import { nowPlaying } from '../apps/music.js';
import { focusTile, onFocus } from './focus.js';
import { togglePopover } from './overlays.js';
import { mostBrightness } from './picture.js';

const pill = (action, value, name, state, icon, active) =>
  `<button class="glass tile wide" ${on(action, value)} aria-pressed="${active}"><i>${symbol(icon, 2.2)}</i><span>${name}<small>${state}</small></span></button>`;
const round = (action, value, name, icon, active) =>
  `<button class="glass tile" ${on(action, value)} aria-label="${name}" title="${name}" ${active == null ? '' : `aria-pressed="${active}"`}>${symbol(icon, 2)}</button>`;
const slider = (key, name, icon, { least = 0, most = 100, disabled = false } = {}) =>
  `<div class="glass tile slider"><label for="cc-${key}">${name}</label><div class="range">${symbol(icon, 2)}<input id="cc-${key}" type="range" min="${least}" max="${most}" ${disabled ? 'disabled' : ''} data-pref="${key}" value="${prefs[key]}" style="--value:${((prefs[key] - least) / (most - least)) * 100}%">${symbol(icon, 2.8)}</div></div>`;

function player() {
  const { album, playing } = nowPlaying();
  return `<div class="glass tile player"><span class="cover" ${album ? `style="--a:${album.colors[0]};--b:${album.colors[1]}"` : ''}></span><b>${album?.name ?? 'Not Playing'}</b><div>
    <button ${on('playing:step', '-1')} aria-label="Previous">${symbol('prev', 1)}</button>
    <button ${on('playing:toggle')} aria-label="${playing ? 'Pause' : 'Play'}">${symbol(playing ? 'pause' : 'play', playing ? 3.4 : 1)}</button>
    <button ${on('playing:step', '1')} aria-label="Next">${symbol('next', 1)}</button></div></div>`;
}

/** The real radios. A tile without its adapter leads to the settings, which say why. */
function radios() {
  const { network, bluetooth } = status() ?? {};
  const wifi = !network?.adapter ? 'No adapter' : !network.wifi ? 'Off' : null;
  const wifiText = wifi ?? (network.name ? esc(network.name) : 'Not connected');
  const bluetoothText = !bluetooth?.adapter ? 'No adapter' : bluetooth.on ? 'On' : 'Off';
  return [
    pill(
      ...(network?.adapter ? ['device:wifi', ''] : ['settings:open', 'wifi']),
      'Wi-Fi',
      wifiText,
      'wifi',
      !wifi,
    ),
    pill(
      ...(bluetooth?.adapter ? ['device:bluetooth', ''] : ['settings:open', 'bluetooth']),
      'Bluetooth',
      bluetoothText,
      'bluetooth',
      Boolean(bluetooth?.on),
    ),
  ];
}

const sampleRadios = () => [
  pill('pref:toggle', 'wifi', 'Wi-Fi', prefs.wifi ? 'Home' : 'Off', 'wifi', prefs.wifi),
  pill(
    'pref:toggle',
    'bluetooth',
    'Bluetooth',
    prefs.bluetooth ? 'On' : 'Off',
    'bluetooth',
    prefs.bluetooth,
  ),
];

export function renderControlCenter() {
  // Only the first drawing after opening may animate.
  $('#control-center').classList.toggle('settled', $('#control-center').childElementCount > 0);
  if ($('#control-center').hidden) return;
  const [wifi, bluetooth] = system ? radios() : sampleRadios();
  $('#control-center').innerHTML =
    wifi +
    player() +
    bluetooth +
    pill('settings:open', 'mode', 'Mode', modes[prefs.mode].name, 'star', false) +
    round('pref:toggle', 'stageManager', 'Stage Manager', 'stage', prefs.stageManager) +
    round('mission-control', '', 'Mission Control', 'windows') +
    round('theme:toggle', '', 'Dark appearance', 'contrast', isDark()) +
    round('lock', '', 'Lock screen', 'lock') +
    focusTile() +
    slider('brightness', 'Display', 'sun', {
      least: system ? 5 : 0,
      most: mostBrightness(),
    }) +
    slider('volume', system && !status()?.sound ? 'Sound: no output' : 'Sound', 'volume', {
      disabled: Boolean(system && !status()?.sound),
    });
  $$('#control-center .tile').forEach((tile) => addLens(tile, 9));
}

export function initControlCenter() {
  registerActions({
    'control-center': (_, element) => {
      if ($('#control-center').hidden) $('#control-center').innerHTML = '';
      if (!togglePopover('#control-center', element)) return;
      renderControlCenter();
      if (system) refreshStatus();
    },
    'pref:toggle': (key) => setPref(key, !prefs[key]),
  });
  onFocus(renderControlCenter);
  onPrefChange((key) => {
    if (key !== 'brightness' && key !== 'volume') renderControlCenter();
  });
}
