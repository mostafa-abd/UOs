import { $ } from '../core/dom.js';

/** Space between two desktops while they slide, in pixels. */
export const SPACE_GAP = 48;
export const stride = () => innerWidth + SPACE_GAP;

let ghost = null;

function addGhost() {
  const scene = $('#scene');
  ghost = scene.cloneNode(true);
  ghost.id = 'scene-ghost';
  ghost.inert = true;
  const from = $('#wallpaper');
  const to = $('canvas', ghost);
  to.getContext('2d', { alpha: false }).drawImage(from, 0, 0);
  scene.after(ghost);
}

/**
 * Every desktop shows the same wallpaper and icons, so two copies are enough to draw any
 * position between two spaces.
 */
export function drawScene(position) {
  const part = position - Math.floor(position);
  if (part < 0.001 || part > 0.999) {
    ghost?.remove();
    ghost = null;
    $('#scene').style.translate = '';
    return;
  }
  if (!ghost) addGhost();
  $('#scene').style.translate = `${-part * stride()}px`;
  ghost.style.translate = `${(1 - part) * stride()}px`;
}
