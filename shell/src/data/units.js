/** What Calculator converts. A unit is [id, name, how much of the first unit it is]. */
const PI = Math.PI;
export const measures = {
  length: {
    name: 'Length',
    from: ['cm', 'in'],
    units: [
      ['m', 'Meters', 1],
      ['mm', 'Millimeters', 0.001],
      ['cm', 'Centimeters', 0.01],
      ['km', 'Kilometers', 1000],
      ['um', 'Micrometers', 1e-6],
      ['nm', 'Nanometers', 1e-9],
      ['in', 'Inches', 0.0254],
      ['ft', 'Feet', 0.3048],
      ['yd', 'Yards', 0.9144],
      ['mi', 'Miles', 1609.344],
      ['nmi', 'Nautical miles', 1852],
      ['ly', 'Light years', 9.4607304725808e15],
    ],
  },
  weight: {
    name: 'Weight',
    from: ['kg', 'lb'],
    units: [
      ['kg', 'Kilograms', 1],
      ['g', 'Grams', 0.001],
      ['mg', 'Milligrams', 1e-6],
      ['t', 'Metric tons', 1000],
      ['oz', 'Ounces', 0.028349523125],
      ['lb', 'Pounds', 0.45359237],
      ['st', 'Stones', 6.35029318],
      ['ton', 'Short tons (US)', 907.18474],
      ['ct', 'Carats', 0.0002],
      ['ozt', 'Troy ounces (gold)', 0.0311034768],
    ],
  },
  temperature: {
    name: 'Temperature',
    from: ['c', 'f'],
    // [factor, what is added first]: Kelvin = (value + added) × factor.
    units: [
      ['c', 'Celsius', [1, 273.15]],
      ['f', 'Fahrenheit', [5 / 9, 459.67]],
      ['k', 'Kelvin', [1, 0]],
    ],
  },
  area: {
    name: 'Area',
    from: ['m2', 'ft2'],
    units: [
      ['m2', 'Square meters', 1],
      ['cm2', 'Square centimeters', 1e-4],
      ['km2', 'Square kilometers', 1e6],
      ['ha', 'Hectares', 1e4],
      ['feddan', 'Feddans', 4200.833333333333],
      ['in2', 'Square inches', 0.00064516],
      ['ft2', 'Square feet', 0.09290304],
      ['yd2', 'Square yards', 0.83612736],
      ['acre', 'Acres', 4046.8564224],
      ['mi2', 'Square miles', 2589988.110336],
    ],
  },
  volume: {
    name: 'Volume',
    from: ['l', 'galus'],
    units: [
      ['l', 'Liters', 1],
      ['ml', 'Milliliters', 0.001],
      ['m3', 'Cubic meters', 1000],
      ['tsp', 'Teaspoons (US)', 0.00492892159375],
      ['tbsp', 'Tablespoons (US)', 0.01478676478125],
      ['floz', 'Fluid ounces (US)', 0.0295735295625],
      ['cup', 'Cups (US)', 0.2365882365],
      ['pt', 'Pints (US)', 0.473176473],
      ['galus', 'Gallons (US)', 3.785411784],
      ['ptuk', 'Pints (UK)', 0.56826125],
      ['galuk', 'Gallons (UK)', 4.54609],
      ['in3', 'Cubic inches', 0.016387064],
      ['ft3', 'Cubic feet', 28.316846592],
    ],
  },
  speed: {
    name: 'Speed',
    from: ['kmh', 'mph'],
    units: [
      ['kmh', 'Kilometers per hour', 1 / 3.6],
      ['ms', 'Meters per second', 1],
      ['mph', 'Miles per hour', 0.44704],
      ['kn', 'Knots', 1852 / 3600],
      ['fts', 'Feet per second', 0.3048],
      ['c', 'Speed of light', 299792458],
    ],
  },
  time: {
    name: 'Time',
    from: ['h', 'min'],
    units: [
      ['s', 'Seconds', 1],
      ['ms', 'Milliseconds', 0.001],
      ['min', 'Minutes', 60],
      ['h', 'Hours', 3600],
      ['d', 'Days', 86400],
      ['w', 'Weeks', 604800],
      ['y', 'Years (365.25 days)', 31557600],
    ],
  },
  data: {
    name: 'Data',
    from: ['gb', 'mb'],
    units: [
      ['b', 'Bytes', 1],
      ['bit', 'Bits', 1 / 8],
      ['kb', 'Kilobytes (1000)', 1e3],
      ['mb', 'Megabytes', 1e6],
      ['gb', 'Gigabytes', 1e9],
      ['tb', 'Terabytes', 1e12],
      ['kib', 'Kibibytes (1024)', 1024],
      ['mib', 'Mebibytes', 1024 ** 2],
      ['gib', 'Gibibytes', 1024 ** 3],
      ['tib', 'Tebibytes', 1024 ** 4],
    ],
  },
  energy: {
    name: 'Energy',
    from: ['kcal', 'kj'],
    units: [
      ['j', 'Joules', 1],
      ['kj', 'Kilojoules', 1000],
      ['cal', 'Calories', 4.184],
      ['kcal', 'Kilocalories (food)', 4184],
      ['wh', 'Watt hours', 3600],
      ['kwh', 'Kilowatt hours', 3.6e6],
      ['btu', 'BTU', 1055.05585262],
    ],
  },
  power: {
    name: 'Power',
    from: ['kw', 'hp'],
    units: [
      ['w', 'Watts', 1],
      ['kw', 'Kilowatts', 1000],
      ['mw', 'Megawatts', 1e6],
      ['hp', 'Horsepower', 745.6998715822702],
      ['ps', 'Metric horsepower', 735.49875],
    ],
  },
  pressure: {
    name: 'Pressure',
    from: ['bar', 'psi'],
    units: [
      ['pa', 'Pascals', 1],
      ['kpa', 'Kilopascals', 1000],
      ['bar', 'Bars', 1e5],
      ['psi', 'Pounds per square inch', 6894.757293168],
      ['atm', 'Atmospheres', 101325],
      ['mmhg', 'Millimeters of mercury', 133.322387415],
    ],
  },
  angle: {
    name: 'Angle',
    from: ['deg', 'rad'],
    units: [
      ['deg', 'Degrees', 1],
      ['rad', 'Radians', 180 / PI],
      ['grad', 'Gradians', 0.9],
      ['turn', 'Turns', 360],
    ],
  },
  fuel: {
    name: 'Fuel',
    from: ['l100', 'mpgus'],
    // Liters for 100 km. The others say how far one gets, so they are turned around.
    units: [
      ['l100', 'Liters for 100 km', 1],
      ['kml', 'Kilometers per liter', { of: 100 }],
      ['mpgus', 'Miles per gallon (US)', { of: 235.214583 }],
      ['mpguk', 'Miles per gallon (UK)', { of: 282.480936 }],
    ],
  },
};

const toBase = (value, unit) =>
  Array.isArray(unit) ? (value + unit[1]) * unit[0] : unit.of ? unit.of / value : value * unit;
const fromBase = (value, unit) =>
  Array.isArray(unit) ? value / unit[0] - unit[1] : unit.of ? unit.of / value : value / unit;

export function convert(measure, value, from, to) {
  const unitOf = (id) => measures[measure].units.find(([one]) => one === id)[2];
  return fromBase(toBase(value, unitOf(from)), unitOf(to));
}

/** Not more digits than the answer is good for. */
export const converted = (value) => (Number.isFinite(value) ? Number(value.toPrecision(10)) : NaN);

/* ---------- Money ---------- */

/** Money that people ask for, in the order of the menu. The service knows more. */
export const currencies = (
  'EGP USD EUR GBP SAR AED KWD QAR BHD OMR JOD IQD LBP SYP YER MAD TND DZD LYD SDG TRY IRR ILS ' +
  'JPY CNY HKD TWD KRW INR PKR BDT LKR NPR IDR MYR SGD THB VND PHP AUD NZD CAD CHF SEK NOK DKK ' +
  'ISK PLN CZK HUF RON BGN RSD UAH RUB GEL AMD AZN KZT UZS AFN BRL MXN ARS CLP COP PEN UYU BOB ' +
  'PYG CRC GTQ DOP JMD ZAR NGN KES GHS ETB TZS UGX MUR BTC ETH XAU XAG'
).split(' ');

const metals = {
  XAU: 'Gold (troy ounce)',
  XAG: 'Silver (troy ounce)',
  BTC: 'Bitcoin',
  ETH: 'Ether',
};
const namer = new Intl.DisplayNames('en', { type: 'currency' });
export const currencyName = (code) => metals[code] ?? namer.of(code) ?? code;

/** Rates of a day for one US dollar, from a public list: { date, rates: { EGP: 48.1, … } }. */
export function readRates(text) {
  const { date, usd } = JSON.parse(text);
  const rates = {};
  for (const code of currencies) {
    const rate = usd?.[code.toLowerCase()];
    if (Number.isFinite(rate) && rate > 0) rates[code] = rate;
  }
  if (!/^\d{4}-\d\d-\d\d$/.test(date) || !rates.USD) throw new Error('The rates could not be read');
  return { date, rates };
}

export const changeMoney = (value, from, to, { rates }) => (value / rates[from]) * rates[to];

/* ---------- Dates ---------- */

const DAY = 86_400_000;
const at = (text) => {
  const [year, month, day] = text.split('-').map(Number);
  return new Date(Date.UTC(year, month - 1, day));
};
const lastDay = (year, month) => new Date(Date.UTC(year, month + 1, 0)).getUTCDate();

/** Adds years, months and days, or '' beyond the calendar. The 31st of a short month is its last day. */
export function addToDate(text, { years = 0, months = 0, days = 0 }) {
  const date = at(text);
  const all = date.getUTCFullYear() * 12 + date.getUTCMonth() + years * 12 + months;
  const [year, month] = [Math.floor(all / 12), ((all % 12) + 12) % 12];
  const day = Math.min(date.getUTCDate(), lastDay(year, month));
  const end = new Date(Date.UTC(year, month, day) + days * DAY);
  return year > 99 && end.getUTCFullYear() < 10_000 ? end.toISOString().slice(0, 10) : '';
}

/** What lies between two days: { days, years, months, rest }, in whichever order they are given. */
export function between(one, two) {
  const [from, to] = [one, two].sort();
  const days = Math.round((at(to) - at(from)) / DAY);
  let months = (at(to).getUTCFullYear() - at(from).getUTCFullYear()) * 12;
  months += at(to).getUTCMonth() - at(from).getUTCMonth();
  if (addToDate(from, { months }) > to) months--;
  const rest = Math.round((at(to) - at(addToDate(from, { months }))) / DAY);
  return { days, years: Math.floor(months / 12), months: months % 12, rest };
}
