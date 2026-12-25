/** Sums for Search. Calculator can more, see formula.js. No DOM and no eval. */
export const formatNumber = (value) =>
  Number.isFinite(value) ? String(Number(value.toPrecision(10))) : 'Error';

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
