/** The programmer's side of Calculator: bits, four bases, and logic. */
import { registerActions } from '../core/actions.js';
import { esc, on } from '../core/dom.js';
import { prefs, setPref } from '../core/prefs.js';
import {
  bases,
  digitsOf,
  flipBit,
  newProgrammer,
  pressProgrammer,
  programKeys,
  setProgrammer,
  spaced,
  widths,
} from '../core/programmer.js';
import { renderWindow } from '../shell/windows.js';
import { segmented } from './ui.js';

const keys = [
  'A B 7 8 9 ÷ AND OR',
  'C D 4 5 6 × XOR NOT',
  'E F 1 2 3 − << >>',
  'AC ⌫ ± 0 mod + =',
].flatMap((row) => row.split(' '));
const labels = {
  AC: 'Clear',
  '⌫': 'Delete',
  '±': 'Change sign',
  '÷': 'Divide',
  '×': 'Multiply',
  '−': 'Subtract',
  '+': 'Add',
  '=': 'Equals',
  '<<': 'Move the bits to the left',
  '>>': 'Move the bits to the right',
  mod: 'What is left after a division',
};
const baseNames = { hex: 'Hexadecimal', dec: 'Decimal', oct: 'Octal', bin: 'Binary' };
const fromKeyboard = {
  ...{ '/': '÷', '*': '×', '-': '−', '+': '+', '=': '=', Enter: '=', Backspace: '⌫' },
  ...{ Escape: 'AC', Delete: 'AC', '%': 'mod', '&': 'AND', '|': 'OR', '^': 'XOR', '~': 'NOT' },
  ...{ '<': '<<', '>': '>>' },
};

let state = null;
/** The settings of the last time, as far as they still make sense. */
function current() {
  if (state) return state;
  const { base, bits, signed } = prefs.calcProgram ?? {};
  state = newProgrammer({
    base: Object.values(bases).includes(base) ? base : 10,
    bits: widths.includes(bits) ? bits : 64,
    signed: signed !== false,
  });
  return state;
}

export function pressProgram(key) {
  state = pressProgrammer(current(), key);
}
/** The key of the window for a key of the keyboard, or nothing. */
export const programKey = (pressed) =>
  /^[0-9a-f]$/i.test(pressed) ? pressed.toUpperCase() : fromKeyboard[pressed];

export function programText() {
  const { value, base, bits } = current();
  return digitsOf(value, base, bits).replace('−', '-');
}

function change(changes) {
  state = setProgrammer(current(), changes);
  const { base, bits, signed } = state;
  setPref('calcProgram', { base, bits, signed });
  renderWindow('calculator');
}

/** The bits from the highest to the lowest, in groups of four, 32 in a row. */
function bitBoard({ value, bits }) {
  const text = digitsOf(value, 2, bits).padStart(bits, '0');
  const group = (from) => {
    const buttons = [...text.slice(from, from + 4)].map((bit, at) => {
      const place = bits - 1 - from - at;
      return `<button ${on('calculator:bit', place)} aria-label="Bit ${place}" aria-pressed="${bit === '1'}">${bit}</button>`;
    });
    const last = bits - from - 4;
    return `<span>${buttons.join('')}<small>${last % 16 ? '' : last}</small></span>`;
  };
  return `<div class="calc-bits">${Array.from({ length: bits / 4 }, (_, at) => group(at * 4)).join('')}</div>`;
}

export function programBody() {
  const now = current();
  const { value, stored, operator, base, bits, signed, problem } = now;
  const written = (one, itsBase) => spaced(digitsOf(one, itsBase, bits), itsBase);
  const shown = written(value, base);
  const small = problem || (operator ? `${written(stored, base)} ${operator}` : '');
  const size = Math.max(0.36, Math.min(1, 17 / shown.length));
  const rows = Object.entries(bases).map(
    ([id, its]) =>
      `<button ${on('calculator:base', its)} aria-pressed="${its === base}" title="${baseNames[id]}"><small>${id.toUpperCase()}</small><span>${written(value, its)}</span></button>`,
  );
  const board = keys.map((key) => {
    const isDigit = /^[0-9A-F]$/.test(key);
    const kind = '÷×−+='.includes(key)
      ? 'operator'
      : ['AC', '⌫', '±'].includes(key)
        ? 'function'
        : programKeys.includes(key) || key === 'NOT'
          ? 'science'
          : '';
    const disabled = isDigit && Number.parseInt(key, 16) >= base ? 'disabled' : '';
    const label = labels[key] ? `aria-label="${labels[key]}" title="${labels[key]}"` : '';
    return `<button class="${kind} ${key === '=' ? 'double' : ''}" ${on('calculator:key', key)} ${label} ${disabled}>${esc(key)}</button>`;
  });
  return `<div class="calc-shown"><small class="${problem ? 'problem' : ''}" role="status">${esc(small)}</small><output style="--size: ${size.toFixed(3)}">${shown}</output></div>
    <div class="calc-bases" role="group" aria-label="Way of writing">${rows.join('')}</div>
    ${bitBoard(now)}
    <div class="calc-width">${segmented(
      'calculator:bits',
      widths.toReversed().map((one) => [one, `${one} bit`]),
      bits,
    )}<span class="calc-signed">With minus<button class="switch" role="switch" aria-checked="${signed}" aria-label="With minus" title="Whether the highest bit is the minus sign" ${on('calculator:signed')}><i></i></button></span></div>
    <div class="keys program">${board.join('')}</div>`;
}

export function initProgram() {
  registerActions({
    'calculator:base': (base) => change({ base: Number(base) }),
    'calculator:signed': () => change({ signed: !current().signed }),
    'calculator:bits': (bits) => change({ bits: Number(bits) }),
    'calculator:bit'(bit) {
      state = flipBit(current(), Number(bit));
      renderWindow('calculator');
    },
  });
}
