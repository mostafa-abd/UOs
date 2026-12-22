import { on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { thumbnail } from '../art/wallpapers.js';
import { deviceNames } from '../data/catalog.js';

export const about = {
  render: () => ({
    className: 'about',
    heading: '',
    body: `<div class="laptop"><i style="background-image:url(${thumbnail(prefs.wallpaper)})"></i></div>
      <h2>Universal OS</h2><p>Prototype 0.1</p>
      <dl><dt>Computer</dt><dd>${deviceNames[prefs.memory]}</dd><dt>Memory</dt><dd>${prefs.memory} GB (demo)</dd><dt>Base</dt><dd>Debian 13 (planned)</dd></dl>
      <button class="text-button" ${on('settings:open', 'general')}>More Info…</button>
      <small>© 2026 Mostafa Abd. All rights reserved.</small>`,
  }),
};
