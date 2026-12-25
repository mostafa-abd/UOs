import { signs } from '../data/keys.js';

/**
 * Names a key press the way menus write it: ⌃⌥⇧⌘ and the key. On a PC keyboard, Alt sits
 * where a Mac has ⌘, so Alt is ⌘. The Windows key is ⌘ too, and both together are ⌥⌘.
 * Keys count by their place, so shortcuts also work while an Arabic layout is on.
 */
const names = {
  ' ': 'Space',
  Escape: '⎋',
  Tab: '⇥',
  Enter: '↩',
  Backspace: '⌫',
  Delete: '⌦',
  Insert: 'Insert',
  Home: '↖',
  End: '↘',
  PageUp: '⇞',
  PageDown: '⇟',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
};

/**
 * The sign of a key. English letters count as they are printed, all else by its place. A key that
 * the user gave another meaning has the new one.
 */
export function signOf({ key = '', code }) {
  if (code?.startsWith('Numpad')) return signs[code];
  if (/^[a-z]$/i.test(key)) return key.toUpperCase();
  return names[key] ?? signs[code];
}

export const hasAppleKeyboard = /^Mac/.test(globalThis.navigator?.platform ?? '');

/** In Mac style the key beside the space bar reaches every app as Ctrl, and Ctrl as the Windows key. */
let isMacStyle = false;
export const setMacStyle = (on) => (isMacStyle = on);

export function modifiersOf(event, apple = hasAppleKeyboard) {
  if (isMacStyle)
    return {
      control: event.metaKey,
      option: event.altKey,
      shift: event.shiftKey,
      command: event.ctrlKey,
    };
  return {
    control: event.ctrlKey,
    option: apple ? event.altKey : event.altKey && event.metaKey,
    shift: event.shiftKey,
    command: apple ? event.metaKey : event.altKey || event.metaKey,
  };
}

const write = ({ control, option, shift, command }, sign) =>
  `${control ? '⌃' : ''}${option ? '⌥' : ''}${shift ? '⇧' : ''}${command ? '⌘' : ''}${sign}`;

/** Returns for example ⇧⌘N, or null for a key that is no shortcut. */
export function keysOf(event, apple = hasAppleKeyboard) {
  const held = modifiersOf(event, apple);
  const sign = signOf(event);
  if (/^F\d+$/.test(sign))
    return held.control || held.option || held.shift || held.command ? null : sign;
  if (!sign || (!held.control && !held.command)) return null;
  return write(held, sign === '⌦' ? '⌫' : sign);
}

/**
 * The same with each key as itself, where Alt is ⌥ and only the Windows key is ⌘. The compositor
 * and Settings count this way.
 */
export function exactKeysOf(event) {
  const sign = signOf(event);
  return sign ? write(modifiersOf(event, true), sign) : null;
}

/** What the engine does with text, in every field of the shell. */
const editKeys = /^(?:⌃[ABCIUVXYZ]|⌃⇧[VZ])$/;

/**
 * Every other key with Ctrl or Alt is a command of the browser that shows the desktop. It would
 * print or save the desktop as a page, load it once more, or close it with all its windows.
 */
export function isEngineKey(event) {
  if (/^(?:F\d+|Browser\w+)$/.test(event.key)) return true;
  if (event.getModifierState?.('AltGraph')) return false;
  const { code = '', ctrlKey, altKey, shiftKey } = event;
  if (altKey && /^(?:Arrow(?:Left|Right)|Home)$/.test(code)) return true;
  if (!/^(?:Key[A-Z]|Digit\d|Equal|Minus|Numpad(?:\d|Add|Subtract))$/.test(code)) return false;
  if (altKey) return true;
  return ctrlKey && !editKeys.test(`⌃${shiftKey ? '⇧' : ''}${signOf(event)}`);
}
