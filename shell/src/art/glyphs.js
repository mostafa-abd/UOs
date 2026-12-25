import { appArt } from './app-art.js';
import { officeGlyphs } from './office-glyphs.js';

/**
 * White signs on a grid of 64 by 64, for apps and settings without art of their own. Original
 * artwork for Universal OS. icons.js gives them their light and their shadow.
 */
export const glyphs = {
  ...appArt,
  ...officeGlyphs,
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
      cloud:
        'M21 45h24a9.500 9.500 0 0 0 1.900-18.800A15 15 0 0 0 18 24.300 10.500 10.500 0 0 0 21 45Z',
      net: 'M32 14a18 18 0 1 0 0 36 18 18 0 0 0 0-36ZM14 32h36M32 14c-10 11-10 25 0 36 10-11 10-25 0-36',
      bat: 'M13 24h33v16H13zM51 29v6M18 29h18v6H18z',
      sand: 'M20 13h24M20 51h24M23 13c0 10 9 13 9 19s-9 9-9 19M41 13c0 10-9 13-9 19s9 9 9 19',
      time: 'M32 14a18 18 0 1 0 0 36 18 18 0 0 0 0-36ZM32 22v11l7 5',
      acc: 'M32 14a18 18 0 1 0 0 36 18 18 0 0 0 0-36ZM32 23h.01M23 28l9 2 9-2M32 30v6l-4 8M32 36l4 8',
      half: 'M32 16a16 16 0 1 0 0 32ZM32 16a16 16 0 0 1 0 32',
      screen: 'M14 18h36v28H14zM20 40h24',
      sun: 'M32 24a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM32 13v4M32 47v4M13 32h4M47 32h4M19 19l3 3M42 42l3 3M45 19l-3 3M22 42l-3 3',
      bars: 'M20 18h24a6 6 0 0 1 0 12H20a6 6 0 0 1 0-12ZM20 34h24a6 6 0 0 1 0 12H20a6 6 0 0 1 0-12ZM20 24h.01M44 40h.01',
      folder:
        'M14 20a3 3 0 0 1 3-3h9l4 5h17a3 3 0 0 1 3 3v19a3 3 0 0 1-3 3H17a3 3 0 0 1-3-3zM14 28h36',
      look: 'M28 17a11 11 0 1 0 0 22 11 11 0 0 0 0-22ZM37 37l10 10',
      shot: 'M15 23v-4a4 4 0 0 1 4-4h4M41 15h4a4 4 0 0 1 4 4v4M49 41v4a4 4 0 0 1-4 4h-4M23 49h-4a4 4 0 0 1-4-4v-4M32 24a8 8 0 1 0 0 16 8 8 0 0 0 0-16z',
      bell: 'M20 41c4-4 2-16 12-22 10 6 8 18 12 22zM28 47h8',
      keys: 'M14 20h36v24H14zM21 28h.01M28 28h.01M36 28h.01M43 28h.01M25 37h14',
      chip: 'M21 21h22v22H21zM28 28h8v8h-8zM26 21v-6M32 21v-6M38 21v-6M26 49v-6M32 49v-6M38 49v-6M21 26h-6M21 32h-6M21 38h-6M49 26h-6M49 32h-6M49 38h-6',
      cam: 'M14 22h24v20H14zM38 30l12-7v18l-12-7',
      finger:
        'M20 40c2-4 2-6 2-9a10 10 0 0 1 20 0c0 7-1 11-3 16M32 30c0 9-2 13-5 18M27 25a6.500 6.500 0 0 1 10 5.500c0 4 0 8-1.500 12M17 32a15 15 0 0 1 26-10',
      printer: 'M22 25V14h20v11M22 41h-7V25h34v16h-7M22 36h20v14H22zM43 30h.01',
      mouse: 'M32 14a12 12 0 0 1 12 12v12a12 12 0 0 1-24 0V26a12 12 0 0 1 12-12ZM32 22v7',
      update: 'M47 28a16 16 0 1 0 0 8M48 18v10H38M32 24v9l6 4',
      backup: 'M17 28a16 16 0 1 1 0 8M16 18v10h10M32 23v10l7 4',
      power: 'M23 20a16 16 0 1 0 18 0M32 14v17',
      shield: 'M32 13l17 6v12c0 11-7 17-17 21-10-4-17-10-17-21V19z',
      pulse: 'M12 33h9l5-13 9 25 6-12h11',
      drive: 'M18 18h28l6 17v13H12V35zM12 35h40M43 42h.01',
      start: 'M27 18l20 14-20 14zM17 18v28',
      sharing:
        'M24 29l16-8M24 35l16 8M19 27a5 5 0 1 0 0 10 5 5 0 0 0 0-10ZM45 14a5 5 0 1 0 0 10 5 5 0 0 0 0-10ZM45 40a5 5 0 1 0 0 10 5 5 0 0 0 0-10Z',
      moon: 'M46 38A17 17 0 1 1 27 15a14 14 0 0 0 19 23Z',
      text: 'M13 45l9-26h2l9 26M17 36h12M50 33v12M50 39a6.500 6.500 0 1 1-13 0a6.500 6.500 0 0 1 13 0',
      snd: 'M15 27v10h7l10 8V19l-10 8zM39 26a9 9 0 0 1 0 12M44 20a17 17 0 0 1 0 24',
    }).map(([k, d]) => [
      k,
      `<path d="${d}" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>`,
    ]),
  ),
  key: '<circle cx="22" cy="32" r="9" fill="none" stroke="#fff" stroke-width="5"/><path d="M31 32h21v9M43 32v7" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>',
  lock: '<rect x="17" y="29" width="30" height="22" rx="6" fill="#fff"/><path d="M23 30v-6a9 9 0 0 1 18 0v6" fill="none" stroke="#fff" stroke-width="4.500"/>',
};
