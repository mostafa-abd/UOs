/** Keyboard layouts. An id is the name in XKB, and for a variant such as us(dvorak) that too. */

/** The ones that the installer offers. Settings lists all others from the computer. */
export const commonLayouts = {
  us: 'English (US)',
  gb: 'English (UK)',
  ara: 'Arabic',
  eg: 'Arabic (Egypt)',
  fr: 'French',
  de: 'German',
  es: 'Spanish',
  tr: 'Turkish',
  ru: 'Russian',
  it: 'Italian',
  pt: 'Portuguese',
};

export const baseOf = (id) => id.split('(')[0];

/** What the menu bar shows: a letter of the language, or a short name. */
const labels = {
  us: 'EN',
  gb: 'EN',
  ara: 'ع',
  eg: 'ع',
  iq: 'ع',
  ma: 'ع',
  sy: 'ع',
  dz: 'ع',
  ir: 'فا',
  af: 'فا',
  pk: 'اُ',
  il: 'א',
  ru: 'РУ',
  ua: 'УК',
  by: 'БЕ',
  bg: 'БГ',
  rs: 'СР',
  mk: 'МК',
  kz: 'ҚА',
  gr: 'ΕΛ',
  in: 'अ',
  np: 'ने',
  bd: 'অ',
  th: 'ก',
  ge: 'ქ',
  am: 'Հ',
  jp: 'あ',
  kr: '한',
  cn: '中',
  latam: 'ES',
  br: 'PT',
};
export const labelOf = (id) =>
  (/latin/.test(id) ? null : labels[baseOf(id)]) ?? baseOf(id).slice(0, 2).toUpperCase();
