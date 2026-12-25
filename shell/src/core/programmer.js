/** Whole numbers of a computer: 8 to 64 bits, in four ways of writing. No DOM. */
export const bases = { hex: 16, dec: 10, oct: 8, bin: 2 };
export const widths = [8, 16, 32, 64];

/** Keeps what fits into so many bits. */
export const wrap = (value, bits, signed) =>
  signed ? BigInt.asIntN(bits, value) : BigInt.asUintN(bits, value);

/** Digits of a negative number are those of its bits, except in base 10. */
export function digitsOf(value, base, bits) {
  if (base === 10) return value.toString().replace('-', '−');
  return BigInt.asUintN(bits, value).toString(base).toUpperCase();
}
/** With spaces that help the eye: 1111 0000, FFFF 0000, 1,000. */
export function spaced(text, base) {
  if (base === 10) return text.replace(/\B(?=(\d{3})+$)/g, ',');
  return text.replace(new RegExp(`\\B(?=(.{${base === 8 ? 3 : 4}})+$)`, 'g'), ' ');
}

const count = (value, bits) => BigInt.asUintN(bits, value) % BigInt(bits);
const operations = {
  '+': (a, b) => a + b,
  '−': (a, b) => a - b,
  '×': (a, b) => a * b,
  '÷': (a, b) => (b ? a / b : null),
  mod: (a, b) => (b ? a % b : null),
  AND: (a, b) => a & b,
  OR: (a, b) => a | b,
  XOR: (a, b) => a ^ b,
  '<<': (a, b, bits) => a << count(b, bits),
  '>>': (a, b, bits) => a >> count(b, bits),
};
export const programKeys = Object.keys(operations);

export const newProgrammer = (settings = {}) => ({
  ...{ value: 0n, stored: null, operator: null, fresh: true, problem: '' },
  ...{ base: 10, bits: 64, signed: true, ...settings },
});

/** The state after one key. */
export function pressProgrammer(state, key) {
  const { value, stored, operator, fresh, base, bits, signed } = state;
  const fit = (number) => wrap(number, bits, signed);
  const next = (changes) => ({ ...state, problem: '', ...changes });
  const settle = () => {
    if (!operator) return value;
    const result = operations[operator](stored, value, bits);
    return result === null ? null : fit(result);
  };
  // C is a digit here.
  if (key === 'AC') return newProgrammer({ base, bits, signed });
  if (key === '⌫') {
    if (fresh) return next({ value: 0n });
    const digits = digitsOf(value, base, bits).slice(0, -1).replace('−', '-');
    const left = digits && digits !== '-' ? readDigits(digits, base) : 0n;
    return next({ value: fit(left) });
  }
  if (/^[0-9A-F]$/.test(key)) {
    if (Number.parseInt(key, 16) >= base) return state;
    if (fresh) return next({ value: BigInt(`0x${key}`), fresh: false });
    const start = base === 10 ? value : BigInt.asUintN(bits, value);
    const digit = BigInt(`0x${key}`);
    const longer = start * BigInt(base) + (start < 0n ? -digit : digit);
    // One digit more than there is room for is not taken.
    const isTooLong =
      base === 10 ? fit(longer) !== longer : longer !== BigInt.asUintN(bits, longer);
    return isTooLong ? state : next({ value: fit(longer) });
  }
  if (key === 'NOT') return next({ value: fit(~value), fresh: true });
  if (key === '±') return next({ value: fit(-value) });
  if (key !== '=' && !operations[key]) return state;
  // A second operator takes the place of the first.
  if (key !== '=' && operator && fresh) return next({ operator: key });
  const result = settle();
  if (result === null)
    return newProgrammer({ base, bits, signed, problem: 'Nothing can be divided by 0' });
  const isEnd = key === '=';
  return next({
    value: result,
    stored: isEnd ? null : result,
    operator: isEnd ? null : key,
    fresh: true,
  });
}

function readDigits(digits, base) {
  const prefix = { 16: '0x', 8: '0o', 2: '0b', 10: '' }[base];
  return digits.startsWith('-') ? -BigInt(prefix + digits.slice(1)) : BigInt(prefix + digits);
}

/** Another width, base or sign. The number keeps its bits, or loses those without a place. */
export function setProgrammer(state, changes) {
  const next = { ...state, ...changes };
  const fit = (value) => (value === null ? null : wrap(value, next.bits, next.signed));
  return { ...next, value: fit(state.value), stored: fit(state.stored), fresh: true };
}

export const flipBit = (state, bit) => ({
  ...state,
  value: wrap(state.value ^ (1n << BigInt(bit)), state.bits, state.signed),
  fresh: true,
});
