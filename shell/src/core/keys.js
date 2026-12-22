/**
 * Names a key press the way menus write it: ⌃⌥⇧⌘ and the key. On a PC keyboard, Alt sits
 * where a Mac has ⌘, so Alt is ⌘. The Windows key is ⌘ too, and both together are ⌥⌘.
 * Keys count by their place, so shortcuts also work while an Arabic layout is on.
 */
const NAMES = {
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backslash: '\\',
  BracketLeft: '[',
  BracketRight: ']',
  Minus: '-',
  Equal: '+',
  Backquote: '`',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  Backspace: '⌫',
  Delete: '⌫',
  Enter: '↩',
  Tab: '⇥',
  Space: 'Space',
  Escape: '⎋',
};

const hasAppleKeyboard = /^Mac/.test(globalThis.navigator?.platform ?? '');

export function modifiersOf(event, apple = hasAppleKeyboard) {
  return {
    control: event.ctrlKey,
    option: apple ? event.altKey : event.altKey && event.metaKey,
    shift: event.shiftKey,
    command: apple ? event.metaKey : event.altKey || event.metaKey,
  };
}

/** Returns for example ⇧⌘N, or null for a key that is no shortcut. */
export function keysOf(event, apple = hasAppleKeyboard) {
  const { code } = event;
  const { control, option, shift, command } = modifiersOf(event, apple);
  if (/^F\d+$/.test(code)) return control || option || shift || command ? null : code;
  if (!control && !command) return null;
  const key = NAMES[code] ?? code.match(/^(?:Key|Digit)(.)$/)?.[1];
  if (!key) return null;
  return `${control ? '⌃' : ''}${option ? '⌥' : ''}${shift ? '⇧' : ''}${command ? '⌘' : ''}${key}`;
}
