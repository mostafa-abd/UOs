/**
 * Amounts of money in another currency: "100 usd in egp", "€20 to dollars". The rates come from
 * open.er-api.com once a day, and only after the user said yes. The sum itself is done here, so
 * the site never sees it.
 */
import { prefs, setPref } from '../core/prefs.js';
import { dateText } from '../core/region.js';
import { call, system } from '../core/system.js';
import { niceNumber, plainDigits } from './sums.js';

const URL = 'https://open.er-api.com/v6/latest/USD';
const DAY = 864e5;

/** Words and signs for the usual ones. All the others are known by their three letters. */
const words = {
  $: 'USD', dollar: 'USD', dollars: 'USD',
  '€': 'EUR', euro: 'EUR', euros: 'EUR',
  '£': 'GBP', sterling: 'GBP', quid: 'GBP',
  '¥': 'JPY', yen: 'JPY', yuan: 'CNY', '₹': 'INR', rupee: 'INR', rupees: 'INR',
  '₺': 'TRY', lira: 'TRY', '₽': 'RUB', '₩': 'KRW', '₪': 'ILS', franc: 'CHF', francs: 'CHF',
  riyal: 'SAR', riyals: 'SAR', dirham: 'AED', dirhams: 'AED', le: 'EGP',
  جنيه: 'EGP', دولار: 'USD', يورو: 'EUR', ريال: 'SAR', درهم: 'AED',
}; // prettier-ignore
/** The ones that exist, so that "3 cup" is not taken for money before there are rates. */
const CODES = new Set(
  'AED AFN ALL AMD ANG AOA ARS AUD AWG AZN BAM BBD BDT BGN BHD BIF BMD BND BOB BRL BSD BTN BWP BYN BZD CAD CDF CHF CLP CNY COP CRC CUP CVE CZK DJF DKK DOP DZD EGP ERN ETB EUR FJD FKP GBP GEL GHS GIP GMD GNF GTQ GYD HKD HNL HRK HTG HUF IDR ILS INR IQD IRR ISK JMD JOD JPY KES KGS KHR KMF KRW KWD KYD KZT LAK LBP LKR LRD LSL LYD MAD MDL MGA MKD MMK MNT MOP MRU MUR MVR MWK MXN MYR MZN NAD NGN NIO NOK NPR NZD OMR PAB PEN PGK PHP PKR PLN PYG QAR RON RSD RUB RWF SAR SBD SCR SDG SEK SGD SHP SLE SOS SRD SSP STN SYP SZL THB TJS TMT TND TOP TRY TTD TWD TZS UAH UGX USD UYU UZS VES VND VUV WST XAF XCD XOF XPF YER ZAR ZMW'.split(
    ' ',
  ),
);
/** These need no second currency to be understood. */
const USUAL = new Set('AED CHF EGP EUR GBP INR JPY KWD QAR SAR USD'.split(' '));
const codeOf = (word) => {
  const code = words[word] ?? word?.toUpperCase();
  return CODES.has(code) ? code : null;
};

/** The currency of this computer's region, for amounts without a second one. */
export function ownCurrency(region = regionNow()) {
  const known = {
    EG: 'EGP', SA: 'SAR', AE: 'AED', US: 'USD', GB: 'GBP', JP: 'JPY', IN: 'INR', TR: 'TRY',
    MA: 'MAD', DZ: 'DZD', TN: 'TND', JO: 'JOD', KW: 'KWD', QA: 'QAR', CH: 'CHF', CA: 'CAD',
    AU: 'AUD', BR: 'BRL', PL: 'PLN', SE: 'SEK', NO: 'NOK', DK: 'DKK', CN: 'CNY', KR: 'KRW',
    DE: 'EUR', FR: 'EUR', IT: 'EUR', ES: 'EUR', NL: 'EUR', AT: 'EUR', BE: 'EUR', PT: 'EUR',
    GR: 'EUR', IE: 'EUR', FI: 'EUR',
  }; // prettier-ignore
  return known[region] ?? null;
}
/** The city of the clock says more about where somebody lives than the language does. */
const cities = {
  Cairo: 'EG',
  Riyadh: 'SA',
  Dubai: 'AE',
  London: 'GB',
  Tokyo: 'JP',
  Istanbul: 'TR',
};
function regionNow() {
  const { timeZone = '', locale = '' } = Intl.DateTimeFormat().resolvedOptions();
  return cities[timeZone.split('/').pop()] ?? locale.split('-')[1] ?? null;
}

/** "100 usd in egp" as { number, from, to }, or null. */
export function readMoney(text) {
  const plain = plainDigits(text.trim().toLowerCase()).replace(/(\d),(?=\d{3}(?!\d))/g, '$1');
  const match =
    /^([$€£¥₹₺₽₩₪])?\s*(\d+\.?\d*|\.\d+)\s*(\p{L}+|[$€£¥₹₺₽₩₪])?(?:\s+(?:in|to|as|into|=|ب|الى|إلى)\s+|\s*(?:→|=|->)\s*|$)(\S*)$/u.exec(
      plain,
    );
  if (!match) return null;
  const word = match[1] ?? match[3];
  const from = codeOf(word);
  // "3 all" and "5 top" are money too, but nobody means that.
  if (!from || !(match[4] || word in words || USUAL.has(from))) return null;
  const own = ownCurrency();
  const to = match[4]
    ? codeOf(match[4])
    : own === from
      ? from === 'USD'
        ? 'EUR'
        : 'USD'
      : (own ?? 'USD');
  return to && to !== from ? { number: Number(match[2]), from, to } : null;
}

const isFresh = (kept, now = Date.now()) => Boolean(kept) && now - kept.at < DAY;
export const knowsRates = () => Boolean(prefs.currencyRates?.rates);
export const mayAskRates = () => prefs.askRates;

export function exchange({ number, from, to }, rates = prefs.currencyRates?.rates) {
  const value = rates && (number / rates[from]) * rates[to];
  return Number.isFinite(value) ? `${niceNumber(Number(value.toFixed(2)))} ${to}` : null;
}
export const ratesFrom = () =>
  dateText(new Date(prefs.currencyRates.since || prefs.currencyRates.at), {
    day: 'numeric',
    month: 'short',
  });

let asking = null;
/** Fetches the rates when they are older than a day. The promise says whether there are some. */
export function askRates() {
  if (!mayAskRates()) return Promise.resolve(false);
  if (isFresh(prefs.currencyRates)) return Promise.resolve(true);
  asking ??= (async () => {
    try {
      const text = system
        ? (await call('web.fetch', URL, {})).text
        : await (await fetch(URL)).text();
      const { result, rates, time_last_update_unix: since } = JSON.parse(text);
      if (result !== 'success' || !(rates?.EUR > 0)) throw new Error('No rates');
      const numbers = Object.entries(rates).filter(([code, rate]) => CODES.has(code) && rate > 0);
      setPref('currencyRates', {
        at: Date.now(),
        since: since * 1000,
        rates: Object.fromEntries(numbers),
      });
    } catch {
      // Older rates are still better than none, and the row says from when they are.
    }
    asking = null;
    return knowsRates();
  })();
  return asking;
}
