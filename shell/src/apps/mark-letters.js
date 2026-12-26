/** The letters of a text that is written on a picture, in Photos and in Screenshot. */
import { $$ } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import { inkFont, isPlain, spaceOf } from '../data/font-look.js';
import { useFontPanel } from '../shell/font-panel.js';

/** A field that is open looks like the text will. */
export function dressMark(field, size) {
  field.dataset.size = size;
  const usual = getComputedStyle(document.body).fontFamily;
  field.style.font = inkFont(prefs.markLook, size, usual, 600);
  field.style.lineHeight = 1.25;
  field.style.letterSpacing = spaceOf(prefs.markLook, size);
}

export const lettersTool = (app) => ({
  action: 'font:open',
  value: `marks ${app}`,
  label: 'Fonts…',
  icon: 'letters',
});

/** What was written before keeps its letters, because each mark has a look of its own. */
export function initMarkLetters() {
  useFontPanel('marks', {
    title: 'For the next text on a picture',
    ...{ least: 10, most: 48, size: 22, takes: ['spacing'] },
    read: () => prefs.markLook,
    write(look) {
      setPref('markLook', isPlain(look) ? {} : look);
      for (const field of $$('.mark-text')) dressMark(field, Number(field.dataset.size));
    },
  });
}
