/** System Settings › Accessibility: seeing, reading aloud, hearing, and help with keys and pointer. */
import { on } from '../core/dom.js';
import { prefs } from '../core/prefs.js';
import { mainKeys } from '../core/shortcuts.js';
import { call, system } from '../core/system.js';
import { symbol } from '../art/icons.js';
import { calmSounds } from '../data/calm.js';
import { colorFilters, pointerColors, voiceKinds, voices } from '../data/access.js';
import { isCalm } from '../shell/calm.js';
import { askSpeech, onSpeech, speechIsComing, speechIsReady } from '../shell/speech.js';
import { cannotChangePicture } from '../shell/picture.js';
import { renderWindow, windows } from '../shell/windows.js';
import { keycaps } from './keys-recorder.js';
import {
  button,
  group,
  heading,
  intro,
  row,
  select,
  slider,
  switchRow,
  toggle,
} from './settings-rows.js';

const note = (text) => `<p class="setting-note">${text}</p>`;
const keysOf = (id) => mainKeys(id).map(keycaps).join('') || 'Off';
/** The same inside of a sentence. */
const press = (id) => mainKeys(id)[0] ?? '';
const way = (id, name, detail) =>
  `<button class="setting way" ${on('settings:open', id)}><span>${name}<small>${detail}</small></span>${symbol('forward', 2.2)}</button>`;
/** With the keys of Windows, ⌘ is the Windows key, and it has some shortcuts of its own. */
const isWindows = () => prefs.keyStyle === 'windows';

/** What the bridge can do here. */
let can = { keyboard: true, mono: true, slow: true };

const overview = () =>
  intro('accessibility', 'Make this computer easier to see, hear and use.') +
  group(
    way('access-see', 'Seeing', 'Zoom, size of text, contrast, colors, pointer'),
    way('access-speak', 'Reading Aloud', 'Selected text, and what has the focus'),
    way('access-hear', 'Hearing', 'Both ears in one, flash of the screen, background sounds'),
    way(
      'access-hands',
      'Keys &amp; Pointer Help',
      'Sticky keys, click by resting, screen keyboard',
    ),
  ) +
  heading('The short list') +
  group(
    row(
      'Open it from everywhere',
      `<span class="value">${keysOf('access')}</span>`,
      isWindows() ? 'Also with the Windows key and U' : '',
    ),
    toggle('menuAccess', 'Show in menu bar'),
  );

const colorsOf = () =>
  `<div class="swatches">${pointerColors.map(([id, name, color]) => `<button ${on('pref:set', `pointerColor=${id}`)} aria-pressed="${prefs.pointerColor === id}" aria-label="${name}" title="${name}" style="--color:${color}"></button>`).join('')}</div>`;

const see = () =>
  heading('Zoom') +
  group(
    row(
      'Enlarge the whole screen',
      button('access:zoom', '', 'On or Off'),
      `${press('zoom')} on and off, ${press('zoom-in')} and ${press('zoom-out')} in steps. ${isWindows() ? 'Or hold the Windows key and turn the wheel, or press + and −.' : 'Or hold ⌃ and turn the wheel.'} It also works on the locked screen.`,
    ),
    slider('zoomStart', 'Strength at the start', '1.25×', '5×', 125, 500),
    toggle('zoomLens', 'Only a lens around the pointer'),
  ) +
  heading('Text') +
  group(
    slider('textSize', 'Size of text', 'Smaller', 'Larger', 90, 150),
    toggle('boldText', 'Bold text'),
  ) +
  note('Most apps follow the next time they are opened. To enlarge everything, use Displays.') +
  heading('Contrast and motion') +
  group(
    toggle('moreContrast', 'Increase contrast', 'Darker text and clear edges, also in many apps'),
    toggle('reduceGlass', 'Reduce glass', 'Solid surfaces. Fastest on old computers.'),
    toggle('reduceMotion', 'Reduce motion'),
  ) +
  heading('Colors') +
  group(
    toggle(
      'invertColors',
      'Invert colors',
      system && cannotChangePicture()
        ? 'Only on the desktop and in the apps of Universal OS. The graphics of this computer cannot do it for the whole screen.'
        : 'White turns black, on the whole screen',
    ),
    select(
      'colorFilter',
      'Color filter',
      colorFilters,
      'For the desktop and the apps of Universal OS. Other apps keep their colors.',
    ),
    way('displays', 'Brightness, warmth and sharpness', 'In Displays, for the whole screen'),
  ) +
  heading('Pointer') +
  group(
    slider('pointerSize', 'Size', 'Normal', 'Very large', 24, 96),
    row('Color', colorsOf()),
    toggle(
      'shakePointer',
      'Shake to find the pointer',
      `It grows for a moment over the desktop and the apps of Universal OS. ${press('find-pointer')} enlarges it everywhere.`,
    ),
  );

function voiceState() {
  if (speechIsReady()) return '';
  if (speechIsReady() == null) return '';
  return group(
    row(
      'Voices',
      button('speech:get', '', speechIsComing() ? 'Downloading…' : 'Download', speechIsComing()),
      '12 MB from Debian, downloaded once. Nothing that is read leaves this computer.',
    ),
  );
}

const speak = () =>
  intro('access-speak', 'The computer reads to you, in the language of the text.') +
  voiceState() +
  group(
    row(
      'Read the selected text',
      `<span class="value">${keysOf('read-text')}</span>`,
      'Select text in any app and press the keys. The same keys stop the reading.',
    ),
    toggle(
      'reader',
      'Read what has the focus',
      `Names the item that the keyboard or the pointer reaches, on the desktop and in the apps of Universal OS. ${press('reader')} turns it on and off.`,
    ),
  ) +
  heading('Voice') +
  group(
    select('speechVoice', 'For Latin letters', voices, 'Other languages use their own voice'),
    select('speechKind', 'Sound', voiceKinds),
    slider('speechRate', 'Speed', 'Slow', 'Fast', 80, 400),
    slider('speechPitch', 'Pitch', 'Low', 'High', 0, 99),
    row('Try it', button('speech:try', '', 'Play')),
  );

const hear = () =>
  intro('access-hear', 'See or hear what you would miss.') +
  group(
    toggle(
      'monoSound',
      'Play both sides in both ears',
      can.mono
        ? 'Mono sound. For people who hear with one ear.'
        : 'This version of the system cannot do it.',
    ),
    toggle('flashSound', 'Flash the screen for messages', 'Also when their sound is off'),
  ) +
  heading('Background sounds') +
  group(
    switchRow('Play', isCalm(), on('calm:toggle'), 'Hides distracting noise, and helps some ears'),
    select('calmSound', 'Sound', calmSounds),
    slider('calmLevel', 'Volume', 'Quiet', 'Loud', 5, 100),
  ) +
  heading('Captions') +
  note(
    'Player and Browser show the captions that come with a film. Captions for everything you hear are not available yet: creating them automatically requires a fast processor and a download of about 1 GB.',
  );

const TIMES = [
  ['600', 'Short'],
  ['1000', '1 second'],
  ['1500', '1.5 seconds'],
  ['2500', '2.5 seconds'],
];

const KEY_TIMES = [
  ['200', '0.2 seconds'],
  ['300', '0.3 seconds'],
  ['500', '0.5 seconds'],
  ['800', '0.8 seconds'],
  ['1200', '1.2 seconds'],
];
const LATER = 'It works as soon as the system is installed.';

const hands = () =>
  intro('access-hands', 'For people who find a keyboard or a mouse difficult to use.') +
  heading('Keyboard') +
  group(
    toggle(
      'stickyKeys',
      'Sticky keys',
      'Press ⇧, ⌃, ⌥ and ⌘ one after the other instead of together. Pressed twice, a key stays down until you press it again.',
    ),
    toggle(
      'slowKeys',
      'Slow keys',
      can.slow
        ? 'A key counts only when it is held for a moment. A key that is only touched does nothing.'
        : LATER,
    ),
    ...(prefs.slowKeys ? [select('slowTime', 'Hold it for', KEY_TIMES)] : []),
    toggle(
      'bounceKeys',
      'Bounce keys',
      can.slow ? 'A key that is pressed twice in a row by mistake counts once.' : LATER,
    ),
    ...(prefs.bounceKeys ? [select('bounceTime', 'Counts again after', KEY_TIMES)] : []),
    toggle(
      'screenKeyboard',
      'Keyboard on the screen',
      can.keyboard
        ? `Types into any app with the pointer or a finger. ${press('screen-keyboard')}`
        : 'This version of the system does not have it.',
    ),
    way('keyboard', 'How keys repeat', 'In Keyboard'),
  ) +
  heading('Pointer') +
  group(
    toggle(
      'numpadPointer',
      'Move the pointer with the number keys',
      '8, 4, 6 and 2 move the pointer, and 5 clicks. + double-clicks, 0 holds the button and . releases it. − changes to the right button, / back to the left one.',
    ),
    toggle(
      'dwellClick',
      'Click by resting the pointer',
      'The menu bar then offers a right click, two clicks, or holding. It also clicks after you stop typing, so it is best combined with the keyboard on the screen.',
    ),
    ...(prefs.dwellClick ? [select('dwellTime', 'After', TIMES)] : []),
  ) +
  note('Not possible yet: commands by voice.');

export const accessPanes = {
  accessibility: overview,
  'access-see': see,
  'access-speak': speak,
  'access-hear': hear,
  'access-hands': hands,
};

const draw = () => windows.has('settings') && renderWindow('settings');

export function openAccessPane(id) {
  if (!system) return;
  if (id === 'access-speak') askSpeech();
  if (id === 'access-hear' || id === 'access-hands')
    call('access.state').then(
      (state) => {
        const isNew = JSON.stringify(state) !== JSON.stringify(can);
        can = state;
        if (isNew) draw();
      },
      () => {},
    );
}

export const initAccessPanes = () => onSpeech(draw);
