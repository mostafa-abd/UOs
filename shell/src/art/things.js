/** Folders, files, disks and the trash. They stand by themselves, without a tile. */
import { word } from './app-art.js';
import { fade, lightness, mix, rounded, solid, stop } from './light.js';

const light = `<defs><linearGradient id="@r" x2="0" y2="1">${stop('#fff')}${stop('#fff', 0.4, 0.3)}${stop('#fff', 0.8, 0)}${stop('#fff', 1, 0.3)}</linearGradient></defs>`;

/** `mark` is the path of a line symbol on a grid of 24. It is pressed into the front. */
export function folder(color, mark) {
  const deep = mix(color, '#00305c', 0.3);
  const emboss = mark
    ? `<g transform="translate(20.300 27.300) scale(.98)" fill="none" stroke-width="1.750" stroke-linecap="round" stroke-linejoin="round"><path d="${mark}" stroke="#fff" stroke-opacity=".55" transform="translate(0 .85)"/><path d="${mark}" stroke="${mix(color, '#00305c', 0.42)}"/></g>`
    : '';
  return (
    light +
    solid(
      'M4 15.500A5.500 5.500 0 0 1 9.500 10h11.300c1.700 0 2.900.5 4 1.600l1.700 1.700c.8.8 1.700 1.100 2.900 1.100H54.500a5.500 5.500 0 0 1 5.500 5.500V40H4z',
      {
        face: [mix(color, '#00406e', 0.12), mix(color, '#00406e', 0.34)],
        side: deep,
        thick: 0,
        soft: 1,
        strong: 0.24,
        rim: 0.7,
      },
    ) +
    solid(rounded(8, 17.5, 48, 20, 2.5), {
      face: ['#ffffff', '#e8edf5'],
      side: '#c5ccd8',
      thick: 0,
      soft: 0.6,
      strong: 0.14,
      rim: 0,
    }) +
    solid(rounded(3.5, 21.5, 57, 34.5, 5.5), {
      face: [mix(color, '#ffffff', 0.4), color],
      side: deep,
      thick: 1.4,
      soft: 1.2,
      strong: 0.3,
      more: emboss,
    })
  );
}

/** `paper` are the colors of the page, from the top to the bottom. */
export function file(label, color, paper = ['#ffffff', '#eceff5']) {
  const text = label.toUpperCase().replace(/[^A-Z0-9]/g, '');
  const page = 'M17 4.500h20.500L52 19v36a5 5 0 0 1-5 5H17a5 5 0 0 1-5-5V9.500a5 5 0 0 1 5-5z';
  const corner = 'M37.500 4.500 52 19H41.500a4 4 0 0 1-4-4z';
  const ink = lightness(color) > 0.7 ? '#26282e' : '#ffffff';
  const line =
    '<path d="M19 17h12M19 24h12M19 31h26" stroke="#cdd2dc" stroke-width="2.200" stroke-linecap="round"/>';
  const band = text
    ? solid(rounded(8, 37.5, 48, 15.5, 4.5), {
        face: [mix(color, '#ffffff', 0.24), color],
        side: mix(color, '#000000', 0.35),
        thick: 1.2,
        soft: 0.9,
        strong: 0.32,
      }) +
      `<g fill="${ink}">${word(text, 32, 49.3, text.length > 3 ? 7.6 : 8.8, { space: 0.4 })}</g>`
    : '';
  return (
    light +
    solid(page, {
      face: paper,
      side: '#b9c0cd',
      thick: 1.1,
      soft: 1.1,
      strong: 0.3,
      more: line,
      rim: 0,
    }) +
    solid(corner, {
      face: ['#f4f6fa', '#ccd3df'],
      side: '#b9c0cd',
      thick: 0,
      down: 0.7,
      soft: 0.7,
      strong: 0.26,
      rim: 0.8,
    }) +
    band
  );
}

/** The colors of a disk: its top, its front and its side. */
const diskColors = {
  inside: ['#f6f8fb', '#d3d8e1', '#eef1f5', '#b3bac7', '#777f8f'],
  outside: ['#ffe0a6', '#ffc061', '#ffc163', '#f0922a', '#a85c0a'],
  server: ['#c9e6ff', '#86c3ff', '#7dbcff', '#2f80e4', '#164a94'],
};
const diskIn = (color) => [
  mix(color, '#ffffff', 0.66),
  mix(color, '#ffffff', 0.36),
  mix(color, '#ffffff', 0.34),
  color,
  mix(color, '#000000', 0.38),
];

export function disk(kind, color) {
  if (kind === 'disc') return light + disc();
  const [top, bottom, front, end, side] = color ? diskIn(color) : diskColors[kind];
  const [define, lamp] = fade('#7dffa8', '#1fc254');
  return (
    light +
    solid(
      'M18.300 10.500h27.400a5 5 0 0 1 4.800 3.500L58.500 41H5.500l8-27a5 5 0 0 1 4.800-3.500z',
      { face: [top, bottom], side: front, thick: 0, soft: 1.2, strong: 0.26 },
    ) +
    `<path d="M20 15.500h24l1.400 4.700H18.600z" fill="#fff" fill-opacity=".5"/>` +
    solid(rounded(5, 36.5, 54, 17.5, 5.5), {
      face: [front, end],
      side,
      thick: 1.5,
      soft: 1.3,
      strong: 0.32,
      more: `<path d="M12 45.200h22" stroke="#000" stroke-opacity=".2" stroke-width="2" stroke-linecap="round"/><path d="M12 45.900h22" stroke="#fff" stroke-opacity=".6" stroke-width="1" stroke-linecap="round"/><defs>${define}</defs><circle cx="50.500" cy="45.200" r="4" fill="#3dff8a" fill-opacity=".2"/><circle cx="50.500" cy="45.200" r="2.300" fill="${lamp}" stroke="#0a7a30" stroke-width=".5"/>`,
    })
  );
}

const disc = () => {
  const [define, silver] = fade('#ffffff', '#b8c0ce', { along: 'x2="1" y2="1"' });
  const beam = (path, color, opacity) =>
    `<path d="${path}" fill="${color}" fill-opacity="${opacity}"/>`;
  return (
    `<defs>${define}</defs>` +
    solid(
      'M32 6a26 26 0 1 0 0 52 26 26 0 1 0 0-52zM32 28.500a3.500 3.500 0 1 1 0 7 3.500 3.500 0 1 1 0-7z',
      {
        face: silver,
        side: '#7f8797',
        thick: 1.2,
        soft: 1.3,
        strong: 0.32,
        rule: 'evenodd',
        more:
          beam('M36.200 25.200 47 11a26 26 0 0 1 8 9.500L39 28z', '#8fd0ff', 0.55) +
          beam('M39 28 55 20.500a26 26 0 0 1 2.700 8.500L40 30.500z', '#c5a6ff', 0.5) +
          beam('M27.800 38.800 17 53a26 26 0 0 1-8-9.500L25 36z', '#ffb7d0', 0.45) +
          beam('M25 36 9 43.500A26 26 0 0 1 6.300 35L24 33.500z', '#ffe08f', 0.45),
      },
    ) +
    '<circle cx="32" cy="32" r="8" fill="none" stroke="#fff" stroke-opacity=".8" stroke-width="2.600"/><circle cx="32" cy="32" r="9.500" fill="none" stroke="#5a6274" stroke-opacity=".3" stroke-width=".6"/>'
  );
};

/** Sheets of paper that somebody pressed into balls: points of each fold, and how light it is. */
const crumpled = [
  ['#dfe4ec', '12.500 14 14 6.500 20 3 26.500 5 30 14'],
  ['#ffffff', '14 6.500 20 3 21.500 8.500 16.500 11'],
  ['#c3cad7', '21.500 8.500 26.500 5 30 14 23 14'],
  ['#eef1f6', '16.500 11 21.500 8.500 23 14 15 14'],
  ['#e3e7ee', '38 14 41 6 47 4.500 51.500 8 52 14'],
  ['#ffffff', '41 6 47 4.500 46 9.500 42.500 10.500'],
  ['#bcc4d2', '46 9.500 51.500 8 52 14 45 14'],
  ['#d5dbe5', '26 14 27.500 5.500 34 1.500 41 3.500 43 14'],
  ['#fbfcfe', '27.500 5.500 34 1.500 36 7 30.500 9.500'],
  ['#b4bccb', '36 7 41 3.500 43 14 36.500 14'],
  ['#edf0f5', '30.500 9.500 36 7 36.500 14 28 14'],
]
  .map(
    ([color, points]) =>
      `<polygon points="${points}" fill="${color}" stroke="${mix(color, '#7a8396', 0.35)}" stroke-width=".4" stroke-linejoin="round"/>`,
  )
  .join('');

export function trash(full) {
  const glass = `<defs><linearGradient id="@g" x2="1" y2="0">${stop('#ffffff', 0, 0.85)}${stop('#e6eaf1', 0.2, 0.5)}${stop('#cdd3de', 0.62, 0.42)}${stop('#ffffff', 0.86, 0.75)}${stop('#b9c1cf', 1, 0.7)}</linearGradient><linearGradient id="@m" x2="0" y2="1">${stop('#5d6677', 0, 0.42)}${stop('#8a93a5', 1, 0.12)}</linearGradient></defs>`;
  const bin = 'M9 12h46l-4.200 41.500c-.300 3.400-8.500 6-18.800 6s-18.500-2.600-18.800-6z';
  const balls = full ? crumpled : '';
  const ribs = [17.5, 24.7, 32, 39.3, 46.5]
    .map((x) => {
      const foot = 32 + (x - 32) * 0.83;
      return `M${x} 17 ${foot.toFixed(1)} 56`;
    })
    .join('');
  return (
    light +
    glass +
    `<ellipse cx="32" cy="12" rx="23" ry="4.500" fill="url(#@m)"/>${balls}` +
    solid(bin, { face: 'url(#@g)', side: '#8f98a8', thick: 0, soft: 1.2, strong: 0.05, rim: 0 }) +
    `<path d="${ribs}" stroke="#6b7486" stroke-opacity=".3" stroke-width="1.300" fill="none"/><path d="${ribs}" stroke="#fff" stroke-opacity=".5" stroke-width=".7" transform="translate(.9 0)" fill="none"/>` +
    '<path d="M11 29.500c4 2.300 12 3.500 21 3.500s17-1.200 21-3.500M12.300 43c4 2.300 11.200 3.500 19.700 3.500s15.700-1.200 19.700-3.500" fill="none" stroke="#6b7486" stroke-opacity=".26" stroke-width="1.200"/>' +
    '<path d="M9 12c0 2.500 10.300 4.500 23 4.500S55 14.500 55 12" fill="none" stroke="#5d6677" stroke-opacity=".35" stroke-width="3.400" transform="translate(0 .9)"/><ellipse cx="32" cy="12" rx="23" ry="4.500" fill="none" stroke="#e9edf4" stroke-width="2.600"/><path d="M9.300 11c1.500-2 11-3.700 22.700-3.700S53.200 9 54.700 11" fill="none" stroke="#fff" stroke-width="1"/>'
  );
}
