/**
 * Larger and bolder text. The rules of the style sheets are changed in place, once, and only when
 * somebody asks for it. Everybody else has the styles as they are written.
 */
const SCALE = 'var(--text-scale)';

/** Every size in pixels follows `--text-scale`. */
export const scaled = (value) =>
  value.includes(SCALE) ? value : value.replace(/(\d*\.?\d+)px/g, `calc($1px * ${SCALE})`);

export function bolder(weight) {
  const number = { normal: 400, bold: 700 }[weight] ?? Number(weight);
  return number ? String(Math.min(900, number + (number < 600 ? 200 : 100))) : weight;
}

/** The short form of a font: 600 13px/1.4 name. Without a weight it is a normal one. */
export const bolderFont = (value) =>
  /^\d{3} /.test(value)
    ? value.replace(/^\d{3}/, bolder)
    : /^[\d.]+px/.test(value)
      ? `${bolder('normal')} ${value}`
      : value;

/** What was changed: [the style, the property, how it was before]. */
let changed = [];

function change(style, property, turn) {
  const before = style.getPropertyValue(property);
  const after = before && turn(before);
  if (!after || after === before) return;
  changed.push([style, property, before]);
  style.setProperty(property, after, style.getPropertyPriority(property));
}

function walk(rules, visit) {
  for (const rule of rules) {
    // The description of a font file is no look of a text.
    if (rule.style && rule.constructor.name !== 'CSSFontFaceRule') visit(rule.style);
    const inside = rule.cssRules ?? rule.styleSheet?.cssRules;
    if (inside) walk(inside, visit);
  }
}

let now = '';

/** `size` is in percent. */
export function setTextLook({ size, bold }, { sheets, root } = {}) {
  sheets ??= document.styleSheets;
  root ??= document.documentElement;
  root.style.setProperty('--text-scale', size / 100);
  // For places that cannot grow.
  root.style.setProperty('--text-scale-tight', Math.min(size, 110) / 100);
  const wanted = `${size === 100 ? '' : 'sized'} ${bold ? 'bold' : ''}`;
  if (wanted === now) return;
  now = wanted;
  for (const [style, property, before] of changed.reverse())
    style.setProperty(property, before, style.getPropertyPriority(property));
  changed = [];
  if (wanted === ' ') return;
  for (const sheet of sheets)
    walk(sheet.cssRules, (style) => {
      const short = style.getPropertyValue('font');
      if (size !== 100) change(style, short ? 'font' : 'font-size', scaled);
      if (!bold) return;
      // After the size, so both are undone in the right order.
      if (short) change(style, 'font', (value) => keepingSizes(value, bolderFont));
      else change(style, 'font-weight', bolder);
    });
}

/** The size may be a sum already. */
const keepingSizes = (value, turn) =>
  value.startsWith('calc(') ? `${bolder('normal')} ${value}` : turn(value);
