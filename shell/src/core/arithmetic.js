/** Arithmetic for Calculator and Search. No DOM and no eval. */
export const formatNumber = (value) =>
  Number.isFinite(value) ? String(Number(value.toPrecision(10))) : 'Error';

const operations = {
  '+': (a, b) => a + b,
  '−': (a, b) => a - b,
  '×': (a, b) => a * b,
  '÷': (a, b) => a / b,
};

export const newCalculator = () => ({ stored: null, operator: null, shown: '0', fresh: true });

/** Returns the next calculator state after one key. */
export function pressKey(state, key) {
  const next = { ...state };
  const value = () => parseFloat(next.shown);
  if (key === 'C') return newCalculator();
  if (/^\d$/.test(key)) {
    next.shown = next.fresh || next.shown === '0' ? key : (next.shown + key).slice(0, 12);
    next.fresh = false;
  } else if (key === '.') {
    if (next.fresh) next.shown = '0.';
    else if (!next.shown.includes('.')) next.shown += '.';
    next.fresh = false;
  } else if (key === '⌫') {
    next.shown = next.fresh || next.shown.length < 2 ? '0' : next.shown.slice(0, -1);
    if (next.shown === '-') next.shown = '0';
  } else if (key === '±') next.shown = formatNumber(-value());
  else if (key === '%') next.shown = formatNumber(value() / 100);
  else {
    if (next.operator && !(next.fresh && key !== '=')) {
      next.shown = formatNumber(operations[next.operator](next.stored, value()));
    }
    next.stored = value();
    next.operator = key === '=' ? null : key;
    next.fresh = true;
  }
  return next;
}

/** Evaluates text such as "12 * (3 + 4)". Returns null when it is not a sum. */
export function evaluate(text) {
  const source = text
    .replace(/\s+/g, '')
    .replace(/[×x]/g, '*')
    .replace(/÷/g, '/')
    .replace(/−/g, '-');
  if (!/^[\d.+\-*/()]+$/.test(source) || !/\d[+\-*/]/.test(source)) return null;
  let at = 0;

  const factor = () => {
    if (source[at] === '-') return (at++, -factor());
    if (source[at] === '(') {
      at++;
      const inner = sum();
      if (source[at++] !== ')') throw new SyntaxError('Missing bracket');
      return inner;
    }
    const match = /^(\d+\.?\d*|\.\d+)/.exec(source.slice(at));
    if (!match) throw new SyntaxError('Expected a number');
    at += match[0].length;
    return Number(match[0]);
  };
  const product = () => {
    let left = factor();
    while (source[at] === '*' || source[at] === '/') {
      left = source[at++] === '*' ? left * factor() : left / factor();
    }
    return left;
  };
  const sum = () => {
    let left = product();
    while (source[at] === '+' || source[at] === '-') {
      left = source[at++] === '+' ? left + product() : left - product();
    }
    return left;
  };

  try {
    const result = sum();
    return at === source.length && Number.isFinite(result) ? result : null;
  } catch {
    return null;
  }
}
