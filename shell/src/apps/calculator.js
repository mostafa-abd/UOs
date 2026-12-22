import { registerActions, runAction } from '../core/actions.js';
import { newCalculator, pressKey } from '../core/arithmetic.js';
import { on } from '../core/dom.js';
import { getActive, renderWindow } from '../shell/windows.js';
import { layerIsOpen } from '../shell/overlays.js';

const keys = [
  '⌫',
  'C',
  '%',
  '÷',
  '7',
  '8',
  '9',
  '×',
  '4',
  '5',
  '6',
  '−',
  '1',
  '2',
  '3',
  '+',
  '±',
  '0',
  '.',
  '=',
];
const fromKeyboard = { '/': '÷', '*': '×', '-': '−', Enter: '=', Backspace: '⌫', c: 'C' };
const names = {
  '⌫': 'Delete',
  '÷': 'Divide',
  '×': 'Multiply',
  '−': 'Subtract',
  '±': 'Change sign',
};
let state = newCalculator();

const kind = (key) => ('÷×−+='.includes(key) ? 'operator' : '⌫C%'.includes(key) ? 'function' : '');

export const calculator = {
  render: () => ({
    className: 'calculator',
    heading: '',
    body: `<output>${state.shown.replace('-', '−')}</output><div class="keys">${keys
      .map(
        (key) =>
          `<button class="${kind(key)} ${key === state.operator && state.fresh ? 'waiting' : ''}" ${on('calculator:key', key)} ${names[key] ? `aria-label="${names[key]}"` : ''}>${key}</button>`,
      )
      .join('')}</div>`,
  }),
  init() {
    registerActions({
      'calculator:key': (key) => {
        state = pressKey(state, key);
        renderWindow('calculator');
      },
    });
    document.addEventListener('keydown', (event) => {
      const typing = /^(INPUT|TEXTAREA)$/.test(document.activeElement?.tagName);
      if (getActive() !== 'calculator' || typing || layerIsOpen() || event.ctrlKey || event.altKey)
        return;
      const key = fromKeyboard[event.key] ?? event.key;
      if (!keys.includes(key)) return;
      event.preventDefault();
      runAction('calculator:key', key);
    });
  },
};
