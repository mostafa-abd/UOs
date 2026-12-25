/** What the countries of the world do differently. Their names and most habits come from the browser. */

const COUNTRIES =
  'AD AE AF AG AI AL AM AO AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GT GU GW GY HK HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS XK YE YT ZA ZM ZW'.split(
    ' ',
  );
export const isCountry = (code) => COUNTRIES.includes(code);

/** Currency → the countries that pay with it. */
const MONEY = {
  EUR: 'AD AT AX BE BL CY DE EE ES FI FR GF GP GR HR IE IT LT LU LV MC ME MF MQ MT NL PM PT RE SI SK SM VA XK YT',
  USD: 'AS BQ EC FM GU IO MH MP PR PW SV TC TL UM US VG VI',
  GBP: 'GB GG IM JE',
  XOF: 'BF BJ CI GW ML NE SN TG',
  XAF: 'CF CG CM GA GQ TD',
  XCD: 'AG AI DM GD KN LC MS VC',
  XPF: 'NC PF WF',
  AUD: 'AU CC CX KI NF NR TV',
  NZD: 'CK NU NZ PN TK',
  DKK: 'DK FO GL',
  NOK: 'NO SJ',
  CHF: 'CH LI',
  MAD: 'EH MA',
  ILS: 'IL PS',
  XCG: 'CW SX',
};
/** The others have one of their own: country and currency. */
const OWN_MONEY =
  'AE AED AF AFN AL ALL AM AMD AO AOA AR ARS AW AWG AZ AZN BA BAM BB BBD BD BDT BG EUR BH BHD BI BIF BM BMD BN BND BO BOB BR BRL BS BSD BT BTN BW BWP BY BYN BZ BZD CA CAD CD CDF CL CLP CN CNY CO COP CR CRC CU CUP CV CVE CZ CZK DJ DJF DO DOP DZ DZD EG EGP ER ERN ET ETB FJ FJD FK FKP GE GEL GH GHS GI GIP GM GMD GN GNF GT GTQ GY GYD HK HKD HN HNL HT HTG HU HUF ID IDR IN INR IQ IQD IR IRR IS ISK JM JMD JO JOD JP JPY KE KES KG KGS KH KHR KM KMF KP KPW KR KRW KW KWD KY KYD KZ KZT LA LAK LB LBP LK LKR LR LRD LS LSL LY LYD MD MDL MG MGA MK MKD MM MMK MN MNT MO MOP MR MRU MU MUR MV MVR MW MWK MX MXN MY MYR MZ MZN NA NAD NG NGN NI NIO NP NPR OM OMR PA PAB PE PEN PG PGK PH PHP PK PKR PL PLN PY PYG QA QAR RO RON RS RSD RU RUB RW RWF SA SAR SB SBD SC SCR SD SDG SE SEK SG SGD SH SHP SL SLE SO SOS SR SRD SS SSP ST STN SY SYP SZ SZL TH THB TJ TJS TM TMT TN TND TO TOP TR TRY TT TTD TW TWD TZ TZS UA UAH UG UGX UY UYU UZ UZS VE VES VN VND VU VUV WS WST YE YER ZA ZAR ZM ZMW ZW ZWG'.split(
    ' ',
  );
const ofOwn = Object.fromEntries(
  OWN_MONEY.flatMap((code, at) => (at % 2 ? [] : [[code, OWN_MONEY[at + 1]]])),
);

export const currencyOf = (country) =>
  Object.keys(MONEY).find((code) => MONEY[code].split(' ').includes(country)) ??
  ofOwn[country] ??
  'USD';

export const currencies = () =>
  [...new Set([...Object.keys(MONEY), ...Object.values(ofOwn)])].sort();

/** Weather in Fahrenheit. */
export const FAHRENHEIT = 'AS BS BZ FM GU KY LR MH MP PR PW UM US VI'.split(' ');
/** Miles and pounds. The United Kingdom has miles on its roads and all else in meters. */
export const MILES = 'AS GU LR MP PR UM US VI'.split(' ');
/** Paper in the size Letter. Everybody else has A4. */
export const LETTER = 'AS CA CL CO CR DO GT GU MP MX NI PA PH PR SV UM US VE VI'.split(' ');
/** The month before the day, in English. */
export const MONTH_FIRST = 'AS CA FM GU LR MH MP PH PR PW UM US VI'.split(' ');

/** [code, name] in the order of the names. */
export function countries(language = 'en') {
  const names = new Intl.DisplayNames([language], { type: 'region' });
  const byName = new Intl.Collator(language).compare;
  return COUNTRIES.map((code) => [code, names.of(code)]).sort((a, b) => byName(a[1], b[1]));
}

/** A method now, and a property in older browsers. */
const ofLocale = (country, method, property) => {
  const place = new Intl.Locale(`und-${country}`);
  return place[method]?.() ?? place[property];
};

export const zonesOf = (country) => ofLocale(country, 'getTimeZones', 'timeZones') ?? [];
/** 0 is Sunday. */
export const firstDayOf = (country) =>
  (ofLocale(country, 'getWeekInfo', 'weekInfo')?.firstDay ?? 1) % 7;
/** The days off, with 0 for Sunday. */
export const weekendOf = (country) =>
  (ofLocale(country, 'getWeekInfo', 'weekInfo')?.weekend ?? [6, 7]).map((day) => day % 7);
export const hasTwelveHours = (country) =>
  /^h1[12]$/.test(ofLocale(country, 'getHourCycles', 'hourCycles')?.[0] ?? 'h23');

/** The country that a time zone belongs to, or null, for example for UTC. */
export const countryOfZone = (zone) =>
  COUNTRIES.find((code) => zonesOf(code).includes(zone)) ?? null;
