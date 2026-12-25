/**
 * What the search field works out: sums such as "2 (3 + 4)^2", "15% of 80" and "sqrt 2", and units
 * such as "12 km in miles". Nothing here touches the page, and nothing is run as code.
 */

/* ---------- Sums ---------- */

const functions = {
  sqrt: Math.sqrt,
  cbrt: Math.cbrt,
  sin: Math.sin,
  cos: Math.cos,
  tan: Math.tan,
  asin: Math.asin,
  acos: Math.acos,
  atan: Math.atan,
  ln: Math.log,
  log: Math.log10,
  log2: Math.log2,
  exp: Math.exp,
  abs: Math.abs,
  round: Math.round,
  floor: Math.floor,
  ceil: Math.ceil,
};
const constants = { pi: Math.PI, π: Math.PI, e: Math.E };

/** Digits of Arabic and Persian count like 0 to 9. */
export const plainDigits = (text) =>
  text
    .replace(/[٠-٩۰-۹]/g, (digit) => String(digit.charCodeAt(0) & 15))
    .replace(/٫/g, '.')
    .replace(/٬/g, ',');

const tidy = (text) =>
  plainDigits(text.toLowerCase())
    .replace(/=\s*$/, '')
    .replace(/(\d),(?=\d{3}(?!\d))/g, '$1')
    .replace(/[×✕]|(?<=[\d)%\s])x(?=[\s\d(])/g, '*')
    .replace(/÷|:/g, '/')
    .replace(/−/g, '-')
    .replace(/\*\*/g, '^')
    .replace(/√/g, 'sqrt ')
    .replace(/²/g, '^2')
    .replace(/³/g, '^3')
    .replace(/%\s*of\b/g, '%*')
    .replace(/\bmod\b/g, '#');

const TOKEN = /\s*(\d+\.?\d*(?:e[+-]?\d+)?|\.\d+|[a-zπ]+2?|[-+*/^%#()!])/y;

function tokensOf(text) {
  const tokens = [];
  TOKEN.lastIndex = 0;
  while (TOKEN.lastIndex < text.trimEnd().length) {
    const match = TOKEN.exec(text);
    if (!match) return null;
    tokens.push(match[1]);
  }
  return tokens;
}

/** The result of a sum, or null when the text is something else. A single number is no sum. */
export function workOut(text) {
  const tokens = tokensOf(tidy(text));
  if (!tokens?.length || tokens.length < 2 || tokens.length > 200) return null;
  const isWord = (token) => /^[a-zπ]/.test(token);
  if (tokens.some((token) => isWord(token) && !(token in functions) && !(token in constants)))
    return null;
  if (!tokens.some((token) => /^[\d.π]/.test(token) || token === 'pi')) return null;
  let at = 0;
  const fail = () => {
    throw new SyntaxError('Not a sum');
  };
  const take = (token) => tokens[at] === token && Boolean(++at);

  /** A number, a bracket or a function. "%" makes it a share: { value, isShare }. */
  function atom() {
    const token = tokens[at++];
    if (token === undefined) return fail();
    if (token === '(') {
      const inner = sum();
      // The last bracket is often forgotten.
      if (!take(')') && at < tokens.length) fail();
      return inner;
    }
    if (token in functions) return functions[token](power());
    if (token in constants) return constants[token];
    return /^[\d.]/.test(token) ? Number(token) : fail();
  }
  function after() {
    let value = atom();
    while (take('!')) {
      if (!Number.isInteger(value) || value < 0 || value > 170) fail();
      let product = 1;
      for (let i = 2; i <= value; i++) product *= i;
      value = product;
    }
    return value;
  }
  function power() {
    if (take('-')) return -power();
    if (take('+')) return power();
    const base = after();
    return take('^') ? base ** power() : base;
  }
  /** A factor, and whether it was written with a percent sign. */
  function share() {
    const value = power();
    return take('%') ? { value: value / 100, isShare: true } : { value, isShare: false };
  }
  function product() {
    const first = share();
    let { value, isShare } = first;
    for (;;) {
      const token = tokens[at];
      const isNext =
        token !== undefined && (token === '(' || isWord(token) || /^[\d.]/.test(token));
      if (take('*')) value *= share().value;
      else if (take('/')) value /= share().value;
      else if (take('#')) value %= share().value;
      else if (isNext) value *= share().value;
      else return { value, isShare };
      isShare = false;
    }
  }
  function sum() {
    let { value } = product();
    for (;;) {
      const sign = take('+') ? 1 : take('-') ? -1 : 0;
      if (!sign) return value;
      const next = product();
      // "80 + 15%" adds 15% of the 80, as on every calculator.
      value += sign * (next.isShare ? value * next.value : next.value);
    }
  }

  try {
    const result = sum();
    return at === tokens.length && Number.isFinite(result) ? result : null;
  } catch {
    return null;
  }
}

/* ---------- Units ---------- */

/** Each family says how many of its first unit another one is: [names, size, sign]. */
const unitFamilies = [
  [
    ['m metre meter metres meters', 1, 'm'],
    ['km kilometre kilometer kilometres kilometers', 1000, 'km'],
    ['cm centimetre centimeter centimetres centimeters', 0.01, 'cm'],
    ['mm millimetre millimeter millimetres millimeters', 0.001, 'mm'],
    ['um µm micrometre micrometer micrometres micrometers', 1e-6, 'µm'],
    ['in inch inches "', 0.0254, 'in'],
    ["ft foot feet '", 0.3048, 'ft'],
    ['yd yard yards', 0.9144, 'yd'],
    ['mi mile miles', 1609.344, 'mi'],
    ['nmi', 1852, 'nmi'],
  ],
  [
    ['kg kilo kilos kilogram kilograms', 1, 'kg'],
    ['g gram grams', 0.001, 'g'],
    ['mg milligram milligrams', 1e-6, 'mg'],
    ['t tonne tonnes', 1000, 't'],
    ['lb lbs pound pounds', 0.45359237, 'lb'],
    ['oz ounce ounces', 0.028349523125, 'oz'],
    ['st stone stones', 6.35029318, 'st'],
  ],
  [
    ['l litre liter litres liters', 1, 'l'],
    ['ml millilitre milliliter millilitres milliliters', 0.001, 'ml'],
    ['cl', 0.01, 'cl'],
    ['m3 m³', 1000, 'm³'],
    ['gal gallon gallons', 3.785411784, 'US gal'],
    ['qt quart quarts', 0.946352946, 'US qt'],
    ['pt pint pints', 0.473176473, 'US pt'],
    ['cup cups', 0.2365882365, 'US cups'],
    ['floz', 0.0295735295625, 'US fl oz'],
    ['tbsp tablespoon tablespoons', 0.01478676478125, 'tbsp'],
    ['tsp teaspoon teaspoons', 0.00492892159375, 'tsp'],
  ],
  [
    ['m2 m² sqm', 1, 'm²'],
    ['km2 km²', 1e6, 'km²'],
    ['cm2 cm²', 1e-4, 'cm²'],
    ['ha hectare hectares', 1e4, 'ha'],
    ['acre acres', 4046.8564224, 'acres'],
    ['feddan feddans', 4200, 'feddan'],
    ['ft2 ft² sqft', 0.09290304, 'ft²'],
    ['mi2 mi²', 2589988.110336, 'mi²'],
  ],
  [
    ['s sec second seconds', 1, 's'],
    ['ms millisecond milliseconds', 0.001, 'ms'],
    ['min minute minutes', 60, 'min'],
    ['h hr hour hours', 3600, 'h'],
    ['d day days', 86400, 'days'],
    ['week weeks', 604800, 'weeks'],
    ['year years', 31557600, 'years'],
  ],
  [
    ['kmh km/h kph', 1, 'km/h'],
    ['mph mi/h', 1.609344, 'mph'],
    ['m/s', 3.6, 'm/s'],
    ['kn knot knots', 1.852, 'kn'],
  ],
  [
    ['b byte bytes', 1, 'bytes'],
    ['kb', 1e3, 'KB'],
    ['mb', 1e6, 'MB'],
    ['gb', 1e9, 'GB'],
    ['tb', 1e12, 'TB'],
    ['kib', 2 ** 10, 'KiB'],
    ['mib', 2 ** 20, 'MiB'],
    ['gib', 2 ** 30, 'GiB'],
    ['tib', 2 ** 40, 'TiB'],
  ],
  [
    ['j joule joules', 1, 'J'],
    ['kj', 1000, 'kJ'],
    ['cal', 4.184, 'cal'],
    ['kcal', 4184, 'kcal'],
    ['wh', 3600, 'Wh'],
    ['kwh', 3.6e6, 'kWh'],
  ],
  [
    ['w watt watts', 1, 'W'],
    ['kw', 1000, 'kW'],
    ['hp', 745.69987158227, 'hp'],
    ['ps', 735.49875, 'PS'],
  ],
  [
    ['bar', 1, 'bar'],
    ['pa', 1e-5, 'Pa'],
    ['kpa', 0.01, 'kPa'],
    ['psi', 0.0689475729, 'psi'],
    ['atm', 1.01325, 'atm'],
    ['mmhg', 0.00133322387415, 'mmHg'],
  ],
  [
    ['deg ° degree degrees', Math.PI / 180, '°'],
    ['rad radian radians', 1, 'rad'],
  ],
];
const known = new Map(
  unitFamilies.flatMap((family, group) =>
    family.flatMap(([names, size, sign]) =>
      names.split(' ').map((name) => [name, { group, size, sign }]),
    ),
  ),
);
/** Heat has no common zero, so it goes through Celsius. */
const heat = {
  c: ['°C', (v) => v, (v) => v],
  f: ['°F', (v) => ((v - 32) * 5) / 9, (v) => (v * 9) / 5 + 32],
  k: ['K', (v) => v - 273.15, (v) => v + 273.15],
};
const heatOf = (name) =>
  ({ celsius: 'c', fahrenheit: 'f', kelvin: 'k' })[name] ?? name.replace(/^°/, '');
/** What a unit is turned into when nobody says it. */
const partners = {
  km: 'mi', mi: 'km', m: 'ft', ft: 'm', cm: 'in', in: 'cm', mm: 'in', yd: 'm', nmi: 'km',
  kg: 'lb', lb: 'kg', g: 'oz', oz: 'g', st: 'kg',
  l: 'gal', gal: 'l', cup: 'ml', cups: 'ml', floz: 'ml', tbsp: 'ml', tsp: 'ml', pt: 'ml', qt: 'l',
  mph: 'km/h', 'km/h': 'mph', kmh: 'mph', kn: 'km/h', 'm/s': 'km/h',
  acre: 'ha', ha: 'acre', acres: 'ha', feddan: 'acre',
}; // prettier-ignore

/** "12 km in miles" as { number, from, to }, or null. `to` is empty when it was left out. */
export function readAmount(text) {
  const plain = plainDigits(text.trim().toLowerCase())
    .replace(/(\d),(?=\d{3}(?!\d))/g, '$1')
    .replace(/\bfl\.? ?oz\b|\bfluid ounces?\b/g, 'floz')
    .replace(/\bsquare (met(?:re|er)s?)\b/g, 'm2')
    .replace(/\bsquare (foot|feet)\b/g, 'ft2');
  const match =
    /^(-?[\d.]+(?:\s*[-+*/]\s*[\d.]+)*)\s*([^\d\s.+*-][^\s]*)(?:\s+(?:in|to|as|into|=)\s+|\s*(?:→|=|->)\s*|$)(\S*)$/.exec(
      plain,
    );
  if (!match) return null;
  const number = /^-?[\d.]+$/.test(match[1]) ? Number(match[1]) : workOut(match[1]);
  return Number.isFinite(number) && number !== null
    ? { number, from: match[2], to: match[3] }
    : null;
}

/** A number as people read it: not more digits than it is worth. */
export const niceNumber = (value) => {
  const size = Math.abs(value);
  if (size !== 0 && (size >= 1e15 || size < 1e-6))
    return value.toPrecision(6).replace(/\.?0+e/, 'e');
  const digits = size >= 100 ? 2 : size >= 1 ? 4 : 6;
  return value.toLocaleString('en', { maximumFractionDigits: digits });
};

/** { value, text, from } of "12 km in miles", or null when these are no units. */
export function convert(text) {
  const amount = readAmount(text);
  if (!amount) return null;
  const { number, from, to } = amount;
  const heatFrom = heat[heatOf(from)];
  const heatTo = heat[to ? heatOf(to) : heatOf(from) === 'c' ? 'f' : 'c'];
  // "5 c" alone may be anything, so a letter needs its partner or the sign for degrees.
  if (heatFrom && heatTo && heatFrom !== heatTo && (to || from.length > 1)) {
    const value = heatTo[2](heatFrom[1](number));
    return { value, text: `${niceNumber(value)} ${heatTo[0]}`, from: `${number} ${heatFrom[0]}` };
  }
  const one = known.get(from);
  const other = known.get(to || partners[from]);
  if (!one || !other || one.group !== other.group || one === other) return null;
  const value = (number * one.size) / other.size;
  return {
    value,
    text: `${niceNumber(value)} ${other.sign}`,
    from: `${niceNumber(number)} ${one.sign}`,
  };
}
