/** App icon glyphs on a 64x64 grid. Original artwork for Universal OS. */
/** A square with corners that ease into the sides instead of starting at once. */
export const SQUIRCLE =
  'M21 4H43C50.500 4 54 5.400 56.300 7.700S60 13.500 60 21V43C60 50.500 58.600 54 56.300 56.300S50.500 60 43 60H21C13.500 60 10 58.600 7.700 56.300S4 50.500 4 43V21C4 13.500 5.400 10 7.700 7.700S13.500 4 21 4Z';

/** Evenly spaced teeth around a circle, drawn as one outline. */
function gear(teeth, outer, inner) {
  const step = (2 * Math.PI) / teeth;
  const point = (radius, angle) =>
    `${(32 + radius * Math.sin(angle)).toFixed(2)} ${(32 - radius * Math.cos(angle)).toFixed(2)}`;
  const tooth = (_, i) => {
    const a = i * step;
    return `${point(inner, a - step * 0.32)}L${point(outer, a - step * 0.2)}L${point(outer, a + step * 0.2)}L${point(inner, a + step * 0.32)}`;
  };
  return `M${Array.from({ length: teeth }, tooth).join('L')}Z`;
}

const grid = (draw) => [0, 1, 2, 3, 4, 5, 6, 7, 8].map((i) => draw(i % 3, (i / 3) | 0, i)).join('');

/**
 * Icons of the built-in apps. `#@w` is white glass, clear at the bottom, and `#@s` a soft
 * shade under a raised part. `clip-path` "@c" keeps wide shapes inside the icon.
 */
const layered = {
  files:
    '<path d="M12.500 22a4 4 0 0 1 4-4h8.300c1.300 0 2.100.4 3 1.300l1.700 1.700h18a4 4 0 0 1 4 4v8h-39z" fill="#fff" fill-opacity=".48"/><rect x="16" y="24" width="32" height="14" rx="2.500" fill="#fff" fill-opacity=".85"/><path d="M11 32h42v13.500a5 5 0 0 1-5 5H16a5 5 0 0 1-5-5z" fill="url(#@s)"/><rect x="11" y="28.500" width="42" height="20" rx="4.800" fill="url(#@w)"/><path d="M15.500 29.300h33" stroke="#fff" stroke-width=".9" stroke-linecap="round"/>',
  browser:
    '<defs><radialGradient id="@g" cx=".36" cy=".26" r=".85"><stop stop-color="#8fe0ff"/><stop offset=".45" stop-color="#2a9bff"/><stop offset="1" stop-color="#0846d8"/></radialGradient></defs><circle cx="32" cy="33.500" r="21" fill="url(#@s)"/><circle cx="32" cy="32" r="21" fill="url(#@g)"/><g fill="none" stroke="#fff" stroke-opacity=".82" stroke-width="1.700"><ellipse cx="32" cy="32" rx="9.200" ry="21"/><path d="M11 32h42M14.200 21.200q17.800 6.200 35.600 0M14.200 42.800q17.800-6.200 35.600 0"/></g><ellipse cx="26.500" cy="19.500" rx="10.500" ry="5.600" fill="#fff" fill-opacity=".28" transform="rotate(-24 26.500 19.500)"/><circle cx="32" cy="32" r="20.600" fill="none" stroke="#fff" stroke-opacity=".5" stroke-width=".8"/>',
  store:
    '<path d="M23.500 27v-5a8.500 8.500 0 0 1 17 0v5" fill="none" stroke="#fff" stroke-opacity=".8" stroke-width="3.200" stroke-linecap="round"/><path d="M14.500 28.500h35l1.200 18a6 6 0 0 1-6 6.400H19.300a6 6 0 0 1-6-6.400z" fill="url(#@s)"/><path d="M15 25h34l1.600 20.400a5.500 5.500 0 0 1-5.500 5.900H18.900a5.500 5.500 0 0 1-5.500-5.900z" fill="url(#@w)"/><path d="M32 30.500v13m-5.700-5.500 5.700 5.700 5.700-5.700" fill="none" stroke="#0b63e5" stroke-width="3.600" stroke-linecap="round" stroke-linejoin="round"/>',
  notes:
    '<defs><linearGradient id="@y" x2="0" y2="1"><stop stop-color="#ffe071"/><stop offset="1" stop-color="#fdb914"/></linearGradient><linearGradient id="@p" x1="1" x2="0" y2="1"><stop stop-color="#ffb44d"/><stop offset="1" stop-color="#ff8420"/></linearGradient></defs><g clip-path="url(#@c)"><path d="M4 4h56v15H4z" fill="url(#@y)"/><path d="M4 19h56v3H4z" fill="url(#@s)"/><path d="M13 31h27M13 39h19M13 47h13" stroke="#c4c7ce" stroke-width="2.300" stroke-linecap="round"/><path d="m29.500 52.500 3.200-10.700L50.300 24.200a3.500 3.500 0 0 1 5 0l2.300 2.300a3.500 3.500 0 0 1 0 5L40 49.200z" fill="#00000018" transform="translate(.6 1.800)"/><path d="m29.500 52.500 3.200-10.700L50.300 24.200a3.500 3.500 0 0 1 5 0l2.300 2.300a3.500 3.500 0 0 1 0 5L40 49.200z" fill="url(#@p)"/><path d="m29.500 52.500 3.200-10.700 7.300 7.400z" fill="#ffe2bd"/><path d="m29.500 52.500 1.300-4.300 3 3z" fill="#4a3b30"/></g>',
  editor:
    '<rect x="14" y="11.500" width="36" height="44" rx="5" fill="url(#@s)"/><rect x="14" y="9.500" width="36" height="44" rx="5" fill="#fff"/><rect x="14.300" y="9.800" width="35.400" height="43.400" rx="4.700" fill="none" stroke="#00000016" stroke-width=".7"/><path d="M20.500 18.500h23M20.500 25.500h23M20.500 32.500h16M20.500 46.500h19" stroke="#c4c7ce" stroke-width="2.300" stroke-linecap="round"/><path d="M20.500 39.500h9" stroke="#0a7cf5" stroke-width="2.300" stroke-linecap="round"/><path d="M32 35.500h5M32 43.500h5M34.500 35.500v8" fill="none" stroke="#0a7cf5" stroke-width="1.900" stroke-linecap="round"/>',
  archives:
    '<path d="M14 28h36v19.500a5.500 5.500 0 0 1-5.500 5.500h-25a5.500 5.500 0 0 1-5.500-5.500z" fill="url(#@s)"/><path d="M14 25h36v20.500a5.500 5.500 0 0 1-5.500 5.500h-25a5.500 5.500 0 0 1-5.500-5.500z" fill="url(#@w)"/><path d="M14 26h36v3H14z" fill="#0000001f"/><rect x="10.500" y="14" width="43" height="12.500" rx="4" fill="#fff"/><rect x="25" y="33" width="14" height="5.200" rx="2.600" fill="#c46f00" fill-opacity=".8"/>',
  activity:
    '<defs><linearGradient id="@y" x2="0" y2="1"><stop stop-color="#7cf5a0"/><stop offset="1" stop-color="#1fcf5f"/></linearGradient></defs><rect x="10" y="14.500" width="44" height="35" rx="6" fill="#fff" fill-opacity=".09" stroke="#fff" stroke-opacity=".2" stroke-width=".9"/><path d="M10 26h44M10 38h44M24.700 14.500v35M39.300 14.500v35" stroke="#fff" stroke-opacity=".12" stroke-width=".9"/><path d="M13 35h7.500l4-9.500 6.500 17 6.500-22 5 14.500H51" fill="none" stroke="url(#@s)" stroke-width="3.400" stroke-linecap="round" stroke-linejoin="round" transform="translate(0 1.800)"/><path d="M13 35h7.500l4-9.500 6.500 17 6.500-22 5 14.500H51" fill="none" stroke="url(#@y)" stroke-width="3.400" stroke-linecap="round" stroke-linejoin="round"/>',
  cleaner:
    '<path d="M29 14.500c1.700 13.500 5.500 17.300 19 19-13.500 1.700-17.300 5.500-19 19-1.700-13.500-5.500-17.300-19-19 13.500-1.700 17.300-5.500 19-19z" fill="url(#@s)"/><path d="M29 13c1.700 13.500 5.500 17.300 19 19-13.500 1.700-17.300 5.500-19 19-1.700-13.500-5.500-17.300-19-19 13.500-1.700 17.300-5.500 19-19z" fill="url(#@w)"/><path d="M47.500 9.500c.7 5.300 2.200 6.800 7.500 7.500-5.300.7-6.800 2.200-7.500 7.500-.7-5.300-2.200-6.800-7.500-7.500 5.300-.7 6.800-2.200 7.500-7.500zM48 43c.500 3.900 1.600 5 5.500 5.500-3.900.5-5 1.600-5.500 5.500-.500-3.900-1.600-5-5.500-5.500 3.900-.500 5-1.600 5.500-5.500z" fill="#fff" fill-opacity=".78"/>',
  terminal:
    '<path d="m14.500 17.500 7.500 6-7.500 6M25.500 31.500h11" fill="none" stroke="#fff" stroke-width="3.600" stroke-linecap="round" stroke-linejoin="round"/>',
  settings: `<path d="${gear(14, 23.5, 19.2)}" fill="url(#@s)" transform="translate(0 1.400)"/><path d="${gear(14, 23.5, 19.2)}M32 16.500a15.500 15.500 0 1 0 0 31 15.500 15.500 0 0 0 0-31Z" fill="url(#@w)" fill-rule="evenodd" stroke="url(#@w)" stroke-width="1" stroke-linejoin="round"/><path d="M32 32V17M32 32l-13 7.500M32 32l13 7.500" stroke="#fff" stroke-opacity=".86" stroke-width="3.600"/><circle cx="32" cy="32" r="6.800" fill="#fff"/><circle cx="32" cy="32" r="2.700" fill="#84888f"/>`,
  setup:
    '<path d="M18 19.500h28a5 5 0 0 1 4.700 3.300l3.300 14H10l3.300-14a5 5 0 0 1 4.700-3.300z" fill="#fff" fill-opacity=".55"/><rect x="10" y="36.500" width="44" height="16" rx="5" fill="url(#@s)"/><rect x="10" y="35" width="44" height="15.500" rx="5" fill="url(#@w)"/><circle cx="46" cy="42.800" r="2.300" fill="#1f9bf5"/><path d="M16.500 42.800h15" stroke="#0a6cf0" stroke-opacity=".35" stroke-width="2.600" stroke-linecap="round"/><path d="M32 9.500v17m-7-6.500 7 7 7-7" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>',
  apps: grid((x, y, i) => {
    const [top, bottom] = [
      ['#ff8077', '#f8382e'],
      ['#ffc95c', '#ff9d0a'],
      ['#5fe07c', '#22b849'],
      ['#5fdcea', '#10a5c0'],
      ['#58b0ff', '#0a6cf2'],
      ['#a08bff', '#6a47e6'],
      ['#ff8fb6', '#f53d78'],
      ['#b3b6bd', '#7d8087'],
      ['#ffa968', '#fa6e1c'],
    ][i];
    const place = `x="${12.6 + x * 13.7}" y="${12.6 + y * 13.7}"`;
    return `<linearGradient id="@${i}" x2="0" y2="1"><stop stop-color="${top}"/><stop offset="1" stop-color="${bottom}"/></linearGradient><rect ${place} width="11.400" height="11.400" rx="3.400" fill="url(#@${i})"/>`;
  }),
  photos:
    '<defs><linearGradient id="@m" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".78"/><stop offset="1" stop-color="#fff" stop-opacity=".3"/></linearGradient><radialGradient id="@o"><stop stop-color="#fff3b8"/><stop offset=".55" stop-color="#ffd23f"/><stop offset="1" stop-color="#ffb01f"/></radialGradient></defs><g clip-path="url(#@c)"><circle cx="43.500" cy="20.500" r="11" fill="#fff" fill-opacity=".2"/><circle cx="43.500" cy="20.500" r="7" fill="url(#@o)"/><path d="M22 60 41.200 34.300a4 4 0 0 1 6.400 0L66 60z" fill="url(#@m)"/><path d="M-2 60 20 29.700a4.600 4.600 0 0 1 7.400 0L49 60z" fill="url(#@s)" transform="translate(0 -1.500)"/><path d="M-2 62 20 31.700a4.600 4.600 0 0 1 7.400 0L49 62z" fill="url(#@w)"/></g>',
  calculator:
    '<rect x="13.500" y="12" width="37" height="11.500" rx="4" fill="#fff" fill-opacity=".9"/><path d="M42 18.500h4" stroke="#33353b" stroke-width="2" stroke-linecap="round"/>' +
    grid((x, y) => {
      const last = x === 2;
      return `<rect x="${13.5 + x * 13.2}" y="${28 + y * 8.6}" width="10.600" height="6.400" rx="3.200" fill="${last ? '#ff9d1f' : '#fff'}" fill-opacity="${last ? 1 : 0.42}"/>`;
    }),
  messages:
    '<path d="M32 16.500c12.200 0 21 7 21 16.200S44.200 49 32 49c-2.200 0-4.300-.2-6.200-.7-2.400 1.900-5.800 3.300-9.800 3.600 1.700-1.900 2.800-4 3.100-6.300-4.900-3-8.100-7.600-8.100-12.900 0-9.200 8.800-16.200 21-16.200z" fill="url(#@s)"/><path d="M32 13.500c12.200 0 21 7 21 16.200S44.200 46 32 46c-2.200 0-4.300-.2-6.200-.7-2.400 1.900-5.800 3.300-9.800 3.600 1.700-1.900 2.800-4 3.100-6.300-4.900-3-8.100-7.600-8.100-12.900 0-9.200 8.800-16.200 21-16.200z" fill="url(#@w)"/>',
  mail: '<rect x="10.500" y="20" width="43" height="30" rx="6" fill="url(#@s)"/><rect x="10.500" y="17" width="43" height="30" rx="6" fill="url(#@w)"/><path d="m13 44.500 13-12.300M51 44.500 38 32.200" stroke="#0a62e0" stroke-opacity=".28" stroke-width="1.500" stroke-linecap="round"/><path d="m12.500 19.500 16 14.300a5.200 5.200 0 0 0 7 0l16-14.300" fill="#fff" stroke="#0a62e0" stroke-opacity=".42" stroke-width="1.700" stroke-linecap="round" stroke-linejoin="round"/>',
  music:
    '<g fill="url(#@s)" transform="translate(0 2)"><ellipse cx="22.300" cy="45.300" rx="6.300" ry="5.100"/><ellipse cx="41" cy="40.800" rx="6.300" ry="5.100"/></g><g fill="url(#@w)"><path d="M24.700 45.300V20.400a3.200 3.200 0 0 1 2.500-3.100l16.200-3.700a3.200 3.200 0 0 1 3.900 3.100v24.100h-3.900V25.200l-14.800 3.400v16.700z"/><ellipse cx="22.300" cy="45.300" rx="6.300" ry="5.100"/><ellipse cx="41" cy="40.800" rx="6.300" ry="5.100"/></g>',
  weather:
    '<defs><radialGradient id="@o" cx=".4" cy=".35"><stop stop-color="#fff0a0"/><stop offset=".6" stop-color="#ffd02e"/><stop offset="1" stop-color="#ffae12"/></radialGradient></defs><circle cx="41" cy="23.500" r="10.500" fill="url(#@o)"/><path d="M21 50.500a10 10 0 0 1-1-19.950 14 14 0 0 1 26.800-1.200A10.700 10.700 0 0 1 45 50.500z" fill="url(#@s)"/><path d="M21 48.500a10 10 0 0 1-1-19.950 14 14 0 0 1 26.800-1.200A10.700 10.700 0 0 1 45 48.500z" fill="url(#@w)"/>',
  reminders: [
    ['#0a84ff', 19],
    ['#ff453a', 32],
    ['#ff9f0a', 45],
  ]
    .map(
      ([c, y]) =>
        `<circle cx="17.500" cy="${y}" r="4.300" fill="none" stroke="${c}" stroke-width="1.500"/><circle cx="17.500" cy="${y}" r="2.500" fill="${c}"/><path d="M27.500 ${y}h23" stroke="#c4c7ce" stroke-width="2" stroke-linecap="round"/>`,
    )
    .join(''),
};

export const glyphs = {
  ...layered,
  play: '<path d="M25 19v26a2 2 0 0 0 3 1.700l21-13a2 2 0 0 0 0-3.400L28 17.300A2 2 0 0 0 25 19z" fill="#fff"/>',
  doc: '<path d="M21 12h16l9 9v28a3 3 0 0 1-3 3H21a3 3 0 0 1-3-3V15a3 3 0 0 1 3-3z" fill="#fff"/><path d="M25 29h14M25 36h14M25 43h9" stroke="#2787d9" stroke-width="3" stroke-linecap="round"/>',
  brush:
    '<path d="M48 13 29 33l5 5 19-20c3-4-2-8-5-5zM26 36c-8 0-5 10-13 12 9 5 19 1 18-7z" fill="#fff"/>',
  code: '<path d="m25 21-11 11 11 11m14-22 11 11-11 11" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>',
  cube: '<path d="m32 13 17 9v20l-17 9-17-9V22z" fill="#fff"/><path d="M32 32v19l17-9V22z" fill="#0002"/>',
  game: '<path d="M21 22h22c9 0 12 23 4 24-4 1-6-7-10-7H27c-4 0-6 8-10 7-8-1-5-24 4-24z" fill="#fff"/><path d="M23 27v8m-4-4h8" stroke="#33415c" stroke-width="3" stroke-linecap="round"/><circle cx="42" cy="31" r="3" fill="#33415c"/>',
  zip: '<rect x="18" y="12" width="28" height="40" rx="4" fill="#fff"/><path d="M32 12v22" stroke="#9a6a12" stroke-width="5" stroke-dasharray="3 3"/><rect x="27" y="36" width="10" height="9" rx="2.500" fill="#9a6a12"/>',
  pen: '<path d="m17 47 3-11 20-20a4 4 0 0 1 6 0l2 2a4 4 0 0 1 0 6L28 44z" fill="#fff"/>',
  film: '<rect x="12" y="18" width="40" height="28" rx="6" fill="#fff"/><path d="M27 25v14l12-7z" fill="#404a7a"/>',
  bank: '<path d="m32 13 20 11H12zM16 28h6v15h-6zM29 28h6v15h-6zM42 28h6v15h-6zM12 46h40v5H12z" fill="#fff"/>',
  person:
    '<circle cx="32" cy="25" r="9" fill="#fff"/><path d="M15 52c0-11 7-16 17-16s17 5 17 16z" fill="#fff"/>',
  ...Object.fromEntries(
    Object.entries({
      wifi: 'M17 29a22 22 0 0 1 30 0M23 36a13 13 0 0 1 18 0M32 44h.01',
      bt: 'm23 24 18 16-9 8V16l9 8-18 16',
      net: 'M32 14a18 18 0 1 0 0 36 18 18 0 0 0 0-36ZM14 32h36M32 14c-10 11-10 25 0 36 10-11 10-25 0-36',
      bat: 'M13 24h33v16H13zM51 29v6M18 29h18v6H18z',
      acc: 'M32 14a18 18 0 1 0 0 36 18 18 0 0 0 0-36ZM32 23h.01M23 28l9 2 9-2M32 30v6l-4 8M32 36l4 8',
      half: 'M32 16a16 16 0 1 0 0 32ZM32 16a16 16 0 0 1 0 32',
      screen: 'M14 18h36v28H14zM20 40h24',
      sun: 'M32 24a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM32 13v4M32 47v4M13 32h4M47 32h4M19 19l3 3M42 42l3 3M45 19l-3 3M22 42l-3 3',
      bars: 'M20 18h24a6 6 0 0 1 0 12H20a6 6 0 0 1 0-12ZM20 34h24a6 6 0 0 1 0 12H20a6 6 0 0 1 0-12ZM20 24h.01M44 40h.01',
      look: 'M28 17a11 11 0 1 0 0 22 11 11 0 0 0 0-22ZM37 37l10 10',
      bell: 'M20 41c4-4 2-16 12-22 10 6 8 18 12 22zM28 47h8',
      keys: 'M14 20h36v24H14zM21 28h.01M28 28h.01M36 28h.01M43 28h.01M25 37h14',
      chip: 'M21 21h22v22H21zM28 28h8v8h-8zM26 21v-6M32 21v-6M38 21v-6M26 49v-6M32 49v-6M38 49v-6M21 26h-6M21 32h-6M21 38h-6M49 26h-6M49 32h-6M49 38h-6',
      cam: 'M14 22h24v20H14zM38 30l12-7v18l-12-7',
      finger:
        'M20 40c2-4 2-6 2-9a10 10 0 0 1 20 0c0 7-1 11-3 16M32 30c0 9-2 13-5 18M27 25a6.500 6.500 0 0 1 10 5.500c0 4 0 8-1.500 12M17 32a15 15 0 0 1 26-10',
      printer: 'M22 25V14h20v11M22 41h-7V25h34v16h-7M22 36h20v14H22zM43 30h.01',
      mouse: 'M32 14a12 12 0 0 1 12 12v12a12 12 0 0 1-24 0V26a12 12 0 0 1 12-12ZM32 22v7',
      power: 'M23 20a16 16 0 1 0 18 0M32 14v17',
      moon: 'M46 38A17 17 0 1 1 27 15a14 14 0 0 0 19 23Z',
      snd: 'M15 27v10h7l10 8V19l-10 8zM39 26a9 9 0 0 1 0 12M44 20a17 17 0 0 1 0 24',
    }).map(([k, d]) => [
      k,
      `<path d="${d}" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>`,
    ]),
  ),
  lock: '<rect x="17" y="29" width="30" height="22" rx="6" fill="#fff"/><path d="M23 30v-6a9 9 0 0 1 18 0v6" fill="none" stroke="#fff" stroke-width="4.500"/>',
};
