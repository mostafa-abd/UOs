/**
 * The locked screen of an installed system is drawn by a program of its own, which cannot see this
 * page. It gets its words in the chosen language, and how the time and the date are written.
 */
import { t } from '../core/language.js';
import { onPrefChange } from '../core/prefs.js';
import { dateShape, twelveHours } from '../core/region.js';
import { call, installed } from '../core/system.js';
import { lockWords } from '../data/lock-words.js';
import { chosenLayouts, layoutName } from './input.js';

const SETTINGS = ['region', 'clockHours', 'dateOrder', 'layouts'];
let sent = '';

/** Again after another language is there. */
export function sendLockWords() {
  if (!installed) return;
  const words = {
    hours24: !twelveHours(),
    date: dateShape({ weekday: 'short', month: 'short', day: 'numeric' }),
    words: lockWords(t, chosenLayouts().map(layoutName)),
  };
  const now = JSON.stringify(words);
  if (now === sent) return;
  sent = now;
  call('session.words', words).catch(() => (sent = ''));
}

export function initLockWords() {
  onPrefChange((key) => SETTINGS.includes(key) && sendLockWords());
  sendLockWords();
}
