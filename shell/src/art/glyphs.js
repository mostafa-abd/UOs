/** App icon glyphs on a 64x64 grid. Original artwork for Universal OS. */
export const SQUIRCLE = 'M32 4C54 4 60 10 60 32S54 60 32 60 4 54 4 32 10 4 32 4Z';

export const glyphs = {
  files:
    '<path d="M12 21a4 4 0 0 1 4-4h9l5 5h18a4 4 0 0 1 4 4v5H12z" fill="#fff" fill-opacity=".55"/><rect x="12" y="26" width="40" height="22" rx="4.500" fill="#fff" fill-opacity=".95"/>',
  browser:
    '<circle cx="32" cy="32" r="20" fill="#fff" fill-opacity=".95"/><g fill="none" stroke="#1b86e6" stroke-width="2.200"><ellipse cx="32" cy="32" rx="8.500" ry="20"/><path d="M12 32h40M15.500 22h33M15.500 42h33"/></g>',
  store:
    '<path d="M16 25h32l1.500 20a5 5 0 0 1-5 5h-25a5 5 0 0 1-5-5z" fill="#fff" fill-opacity=".95"/><path d="M24 31v-8a8 8 0 0 1 16 0v8" fill="none" stroke="#fff" stroke-width="3.500" stroke-linecap="round"/><path d="M32 32v11m-5-5 5 5 5-5" fill="none" stroke="#1673e0" stroke-width="3.500" stroke-linecap="round" stroke-linejoin="round"/>',
  notes:
    '<path d="M17 20h28M17 28h22M17 36h15" stroke="#c3c6cd" stroke-width="3" stroke-linecap="round"/><path d="m27 50 3-10 18-18 7 7-18 18z" fill="#ff9d2b"/><path d="m27 50 3-10 7 7z" fill="#5b4636"/>',
  terminal:
    '<path d="m16 22 8 8-8 8M29 40h13" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>',
  settings:
    '<circle cx="32" cy="32" r="18" fill="none" stroke="#fff" stroke-width="5.500" stroke-dasharray="4.700 4.725"/><circle cx="32" cy="32" r="14" fill="none" stroke="#fff" stroke-width="5"/><circle cx="32" cy="32" r="4.500" fill="#fff"/><path d="M32 28V18M28.500 34l-8.500 5M35.500 34l8.500 5" stroke="#fff" stroke-width="3.500"/>',
  apps: [
    '#ff5a52',
    '#ffb02e',
    '#34c759',
    '#22b8cf',
    '#0a84ff',
    '#7d5cf0',
    '#ff5c93',
    '#8e8e93',
    '#ff8b3d',
  ]
    .map(
      (c, i) =>
        `<rect x="${13.5 + (i % 3) * 13.2}" y="${13.5 + ((i / 3) | 0) * 13.2}" width="10.600" height="10.600" rx="3.500" fill="${c}"/>`,
    )
    .join(''),
  photos:
    '<circle cx="43" cy="22" r="6" fill="#ffd34d"/><path d="M8 47 24 28l10 11 7-7 15 16v2a10 10 0 0 1-10 10H18A10 10 0 0 1 8 50z" fill="#fff" fill-opacity=".9"/><path d="m34 39 7-7 15 16v2a10 10 0 0 1-10 10h-4z" fill="#d7efff"/>',
  calculator:
    '<rect x="15" y="13" width="34" height="11" rx="4" fill="#fff" fill-opacity=".92"/>' +
    [0, 1, 2, 3, 4, 5, 6, 7, 8]
      .map(
        (i) =>
          `<circle cx="${20 + (i % 3) * 12}" cy="${32 + ((i / 3) | 0) * 8.5}" r="3.400" fill="${i % 3 === 2 ? '#ff9d2b' : '#d9dbe2'}"/>`,
      )
      .join(''),
  play: '<path d="M25 19v26a2 2 0 0 0 3 1.700l21-13a2 2 0 0 0 0-3.400L28 17.300A2 2 0 0 0 25 19z" fill="#fff"/>',
  doc: '<path d="M21 12h16l9 9v28a3 3 0 0 1-3 3H21a3 3 0 0 1-3-3V15a3 3 0 0 1 3-3z" fill="#fff"/><path d="M25 29h14M25 36h14M25 43h9" stroke="#2787d9" stroke-width="3" stroke-linecap="round"/>',
  brush:
    '<path d="M48 13 29 33l5 5 19-20c3-4-2-8-5-5zM26 36c-8 0-5 10-13 12 9 5 19 1 18-7z" fill="#fff"/>',
  code: '<path d="m25 21-11 11 11 11m14-22 11 11-11 11" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>',
  cube: '<path d="m32 13 17 9v20l-17 9-17-9V22z" fill="#fff"/><path d="M32 32v19l17-9V22z" fill="#0002"/>',
  game: '<path d="M21 22h22c9 0 12 23 4 24-4 1-6-7-10-7H27c-4 0-6 8-10 7-8-1-5-24 4-24z" fill="#fff"/><path d="M23 27v8m-4-4h8" stroke="#33415c" stroke-width="3" stroke-linecap="round"/><circle cx="42" cy="31" r="3" fill="#33415c"/>',
  messages:
    '<path d="M32 15c12 0 20 7 20 16s-8 16-20 16c-2 0-4 0-6-1l-9 4 2-8c-4-3-7-7-7-11 0-9 8-16 20-16z" fill="#fff"/>',
  zip: '<rect x="18" y="12" width="28" height="40" rx="4" fill="#fff"/><path d="M32 12v22" stroke="#9a6a12" stroke-width="5" stroke-dasharray="3 3"/><rect x="27" y="36" width="10" height="9" rx="2.500" fill="#9a6a12"/>',
  pen: '<path d="m17 47 3-11 20-20a4 4 0 0 1 6 0l2 2a4 4 0 0 1 0 6L28 44z" fill="#fff"/>',
  film: '<rect x="12" y="18" width="40" height="28" rx="6" fill="#fff"/><path d="M27 25v14l12-7z" fill="#404a7a"/>',
  bank: '<path d="m32 13 20 11H12zM16 28h6v15h-6zM29 28h6v15h-6zM42 28h6v15h-6zM12 46h40v5H12z" fill="#fff"/>',
  mail: '<rect x="12" y="18" width="40" height="28" rx="6" fill="#fff"/><path d="m14 21 15 13a4.500 4.500 0 0 0 6 0l15-13" fill="none" stroke="#2f8df0" stroke-width="2.600" stroke-linecap="round"/>',
  music:
    '<path d="M27 44V20l19-4v23" fill="none" stroke="#fff" stroke-width="4" stroke-linejoin="round"/><ellipse cx="22" cy="44" rx="6" ry="5" fill="#fff"/><ellipse cx="41" cy="39" rx="6" ry="5" fill="#fff"/>',
  weather:
    '<circle cx="40" cy="24" r="9.500" fill="#ffd23f"/><path d="M20 48a9 9 0 0 1-.6-18 13 13 0 0 1 24.600-1.500A10 10 0 0 1 43 48z" fill="#fff"/>',
  reminders: [
    ['#0a84ff', 20],
    ['#ff453a', 32],
    ['#ff9f0a', 44],
  ]
    .map(
      ([c, y]) =>
        `<circle cx="18" cy="${y}" r="3.600" fill="none" stroke="${c}" stroke-width="2.400"/><path d="M27 ${y}h22" stroke="#b9bcc4" stroke-width="2.200" stroke-linecap="round"/>`,
    )
    .join(''),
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
      moon: 'M46 38A17 17 0 1 1 27 15a14 14 0 0 0 19 23Z',
      snd: 'M15 27v10h7l10 8V19l-10 8zM39 26a9 9 0 0 1 0 12M44 20a17 17 0 0 1 0 24',
    }).map(([k, d]) => [
      k,
      `<path d="${d}" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>`,
    ]),
  ),
  lock: '<rect x="17" y="29" width="30" height="22" rx="6" fill="#fff"/><path d="M23 30v-6a9 9 0 0 1 18 0v6" fill="none" stroke="#fff" stroke-width="4.500"/>',
};
