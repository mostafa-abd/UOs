/** What the Fonts window needs to know about fonts, apart from drawing them. */

/** fontconfig counts how thick letters are in another way than web pages: [its number, ours]. */
const WEIGHTS = [
  [0, 100],
  [40, 200],
  [50, 300],
  [75, 380],
  [80, 400],
  [100, 500],
  [180, 600],
  [200, 700],
  [205, 800],
  [210, 900],
];

/** The closest thickness, on a line between the two that are known. */
export function cssWeight(value) {
  const next = WEIGHTS.findIndex(([own]) => own >= value);
  if (next === -1) return 900;
  if (next === 0) return 100;
  const [[a, from], [b, to]] = [WEIGHTS[next - 1], WEIGHTS[next]];
  return Math.round(from + ((value - a) / (b - a)) * (to - from));
}

/** A name for CSS, safe inside of double quotes. */
export const cssName = (family) =>
  `"${family.replace(/["\\\n\r\f]/g, (sign) => `\\${sign.codePointAt(0).toString(16)} `)}"`;

export const samples = {
  english: ['English', 'The quick brown fox jumps over the lazy dog.'],
  arabic: ['Arabic', 'نص حكيم له سر قاطع وذو شأن عظيم مكتوب على ثوب أخضر.'],
  letters: ['Letters', 'ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz'],
  numbers: ['Numbers and symbols', '0123456789 .,:;!? ()[]{} +−×÷= %&@#* €$£¥'],
};

export const isFontFile = (name) => /\.(ttf|otf|ttc|otc)$/i.test(name);

export const isOwn = ({ styles }) => styles.some(({ own }) => own);

/** The files of a family that the user added. */
export const ownFiles = ({ styles }) => [...new Set(styles.map(({ own }) => own).filter(Boolean))];

export const groups = {
  all: ['All Fonts', () => true],
  own: ['Added by You', isOwn],
  mono: ['Fixed Width', ({ mono }) => mono],
};

export function fontsIn(list, group, query = '') {
  const wanted = query.trim().toLowerCase();
  return list.filter(
    (font) => groups[group][1](font) && font.family.toLowerCase().includes(wanted),
  );
}
