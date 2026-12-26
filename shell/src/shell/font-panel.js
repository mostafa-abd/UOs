/**
 * One panel for the letters of a text. An app says what its text looks like now and takes the
 * changes: useFontPanel('notes', { title, least, most, size, read, write }). With `takes` it shows
 * only what the app can do: "size", "spacing", "color", "lines" and "features". With `isEven` it
 * offers only fonts whose letters have the same width, and with `leastSpacing` less room to move.
 */
import { registerActions } from '../core/actions.js';
import { $, esc, on } from '../core/dom.js';
import { patch } from '../core/patch.js';
import { prefs, setPref } from '../core/prefs.js';
import { numberText } from '../core/region.js';
import { call, system } from '../core/system.js';
import { chosenFrom, featureName, isPlain, lookStyle, readLook } from '../data/font-look.js';
import { cssWeight } from '../data/fonts.js';
import { symbol } from '../art/icons.js';
import { closeLayer, openLayer } from './overlays.js';

/** The page alone knows no fonts of the computer. */
const DEMO = [
  ['Inter', false],
  ['Georgia', false],
  ['Courier New', true],
].map(([family, mono]) => ({
  family,
  mono,
  styles: [
    { name: 'Regular', weight: 80, slant: 0 },
    { name: 'Bold', weight: 200, slant: 0 },
    { name: 'Italic', weight: 80, slant: 100 },
  ],
}));
const COLORS = ['#ff3b30', '#ff9500', '#34c759', '#0a84ff', '#af52de', '#8e8e93'];

const ALL = ['size', 'spacing', 'color', 'lines', 'features'];

const targets = new Map();
export const useFontPanel = (app, target) => targets.set(app, target);

/** { target, value, look, query, problem }. `value` is what the app opened it for, such as a note. */
let state = null;
let fonts = null;
/** What each font can do, by family and style. */
const abilities = new Map();

const styleName = ({ weight = 400, italic = false }, styles) =>
  styles.find((one) => cssWeight(one.weight) === weight && one.slant > 0 === italic)?.name;
const fontNow = () => fonts?.find(({ family }) => family === state.look.family);
const keyNow = () => {
  const font = fontNow();
  return font && `${font.family}\n${styleName(state.look, font.styles) ?? font.styles[0].name}`;
};

/* ---------- Drawing ---------- */

const isLiked = (family) => prefs.fontFavourites.includes(family);

function familyList() {
  if (!fonts) return '<p class="empty">Searching…</p>';
  const query = state.query.trim().toLowerCase();
  const found = fonts.filter(
    ({ family, mono }) => family.toLowerCase().includes(query) && (mono || !state.target.isEven),
  );
  const row = ({ family }) =>
    `<div class="font-row" data-key="${esc(family)}"><button ${on('font:family', esc(family))} aria-pressed="${family === state.look.family}">${esc(family)}</button><button class="font-star" ${on('font:like', esc(family))} aria-pressed="${isLiked(family)}" aria-label="Favorite" title="Favorite">${symbol('star', 1.8)}</button></div>`;
  const part = (name, list) =>
    list.length ? `<h3 data-key="${name}">${name}</h3>${list.map(row).join('')}` : '';
  const usual = query
    ? ''
    : `<div class="font-row" data-key="usual"><button ${on('font:family', '')} aria-pressed="${!state.look.family}">Letters of the app</button></div>`;
  return (
    usual +
      part(
        'Favorites',
        found.filter(({ family }) => isLiked(family)),
      ) +
      part(
        'All Fonts',
        found.filter(({ family }) => !isLiked(family)),
      ) || '<p class="empty">No font with this name was found</p>'
  );
}

const toggle = (name, label, isOn) =>
  `<button ${on('font:toggle', name)} aria-pressed="${isOn}">${label}</button>`;

function styleRow() {
  const styles = fontNow()?.styles ?? [
    { name: 'Regular', weight: 80, slant: 0 },
    { name: 'Bold', weight: 200, slant: 0 },
  ];
  const now = styleName(state.look, styles);
  return `<label class="font-line"><span>Style</span><span class="select"><select data-font="style" aria-label="Style">${styles
    .map(
      ({ name }, at) =>
        `<option value="${at}" ${name === now ? 'selected' : ''}>${esc(name)}</option>`,
    )
    .join('')}</select>${symbol('select', 2.2)}</span></label>`;
}

function featureRows() {
  const tags = abilities.get(keyNow());
  if (!tags?.length) return '';
  return `<h3>What this font can do</h3><div class="font-features">${tags
    .map((tag) => toggle(tag, featureName(tag), Boolean(state.look.features?.includes(tag))))
    .join('')}</div>`;
}

/** How far the colored part of a slider goes. */
const partOf = (value, least, most) => `${((value - least) / (most - least)) * 100}%`;

function draw() {
  const panel = $('.font-panel');
  if (!panel || !state) return;
  const { look, target } = state;
  const { takes = ALL, leastSpacing = -5 } = target;
  const only = (part, html) => (takes.includes(part) ? html : '');
  const size = look.size ?? target.size;
  const spacing = look.spacing ?? 0;
  const color = look.color ?? '';
  patch($('.font-families', panel), familyList());
  patch(
    $('.font-choices', panel),
    `${styleRow()}
    ${only('size', `<label class="font-line"><span>Size</span><input type="range" data-font="size" min="${target.least}" max="${target.most}" value="${size}" style="--value:${partOf(size, target.least, target.most)}" aria-label="Size"><output>${numberText(size)}</output></label>`)}
    ${only('spacing', `<label class="font-line"><span>Spacing</span><input type="range" data-font="spacing" min="${leastSpacing}" max="20" value="${spacing}" style="--value:${partOf(spacing, leastSpacing, 20)}" aria-label="Spacing"><output>${numberText(spacing)}%</output></label>`)}
    ${only(
      'color',
      `<div class="font-line"><span>Color</span><div class="font-colors"><button ${on('font:color', '')} aria-pressed="${!color}" class="usual">Usual</button>${COLORS.map(
        (one) =>
          `<button ${on('font:color', one)} aria-pressed="${one === color}" aria-label="${one}" style="--color:${one}"></button>`,
      ).join(
        '',
      )}<input type="color" data-font="color" value="${color || '#808080'}" aria-label="Another color" title="Another color"></div></div>`,
    )}
    ${only('lines', `<div class="font-features">${toggle('underline', 'Underline', Boolean(look.underline))}${toggle('strike', 'Strikethrough', Boolean(look.strike))}</div>`)}
    ${only('features', `<div class="font-features">${toggle('ligatures', 'Ligatures', look.ligatures !== false)}</div><div>${featureRows()}</div>`)}`,
  );
  const sample = $('.font-preview p', panel);
  sample.style.cssText = `${lookStyle(look)};font-size:${size}px`;
  $('[data-action="font:usual"]', panel).disabled = isPlain(look);
}

/* ---------- Doing ---------- */

async function askAbilities() {
  const key = keyNow();
  if (!key || abilities.has(key)) return;
  abilities.set(key, []);
  const tags = system
    ? await call('fonts.features', ...key.split('\n')).catch(() => [])
    : ['tnum', 'zero', 'frac', 'ss01', 'cv05', 'case'];
  abilities.set(key, chosenFrom(tags));
  if (state) draw();
}

function change(news) {
  state.look = readLook({ ...state.look, ...news });
  state.target.write(state.look, state.value);
  draw();
  askAbilities();
}

async function open(name) {
  const [app, value = ''] = name.split(' ');
  const target = targets.get(app);
  if (!target) return;
  const look = target.read(value);
  if (!look) return;
  state = { target, value, look: readLook(look), query: '' };
  openLayer(
    `<div class="font-panel glass thick" role="dialog" aria-label="Fonts"><header><h2>Fonts</h2><small>${target.title}</small></header><div class="font-preview"><p dir="auto">The quick brown fox · 0123 · نص حكيم</p></div><div class="font-parts"><div><div class="search-field">${symbol('search', 2)}<input type="search" id="font-find" placeholder="Search" aria-label="Search" autocomplete="off" spellcheck="false"></div><div class="font-families"></div></div><div class="font-choices"></div></div><footer><button class="text-button" ${on('font:usual')}>Letters of the App</button><span class="grow"></span><button class="text-button primary" ${on('layer:close')}>Done</button></footer></div>`,
  );
  $('#font-find').focus();
  draw();
  if (!fonts) fonts = system ? await call('fonts.list').catch(() => null) : DEMO;
  fonts ??= [];
  draw();
  $('.font-families [aria-pressed="true"]')?.scrollIntoView({ block: 'nearest' });
  askAbilities();
}

const isOpen = () => state && $('.font-panel');

function onInput({ target }) {
  if (!isOpen()) return;
  if (target.id === 'font-find') {
    state.query = target.value;
    return draw();
  }
  const { font } = target.dataset;
  if (font === 'size' || font === 'spacing') change({ [font]: Number(target.value) });
  if (font === 'color') change({ color: target.value });
  if (font === 'style') {
    const style = fontNow()?.styles[target.value];
    if (style) change({ weight: cssWeight(style.weight), italic: style.slant > 0 });
    else change({ weight: target.value === '1' ? 700 : 400 });
  }
}

function toggleOne(name) {
  const { look } = state;
  if (name === 'ligatures') return change({ ligatures: look.ligatures === false });
  if (name === 'underline' || name === 'strike') return change({ [name]: !look[name] });
  const old = look.features ?? [];
  change({ features: old.includes(name) ? old.filter((tag) => tag !== name) : [...old, name] });
}

export function initFontPanel() {
  registerActions({
    'font:open': open,
    'font:family': (family) =>
      // Another font has other styles and can do other things.
      change({ family, weight: undefined, italic: undefined, features: undefined }),
    'font:like': (family) => {
      const old = prefs.fontFavourites;
      const next = old.includes(family) ? old.filter((one) => one !== family) : [...old, family];
      setPref('fontFavourites', next);
      draw();
    },
    'font:color': (color) => change({ color }),
    'font:toggle': toggleOne,
    'font:usual': () => {
      state.look = {};
      change({});
      closeLayer();
    },
  });
  document.addEventListener('input', onInput);
}
