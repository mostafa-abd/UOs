/** A PIN opens the locked screen in place of the password. The keeper checks these rules again. */

const SHORTEST = 4;
const LONGEST = 12;

/** The same digit again and again, digits in their order, or one half twice. */
function isSimple(pin) {
  const digits = [...pin].map(Number);
  const steps = digits.slice(1).map((digit, at) => digit - digits[at]);
  const half = pin.length / 2;
  return (
    [-1, 0, 1].some((step) => steps.every((other) => other === step)) ||
    (Number.isInteger(half) && pin.slice(0, half) === pin.slice(half))
  );
}

export function problemWithPin(pin, again) {
  if (!/^[0-9]*$/.test(pin)) return 'A PIN can only contain digits.';
  if (pin.length < SHORTEST || pin.length > LONGEST)
    return `A PIN has ${SHORTEST} to ${LONGEST} digits.`;
  if (isSimple(pin)) return 'This PIN is too easy to guess. Choose another one.';
  if (pin !== again) return 'The two PINs do not match.';
  return '';
}
