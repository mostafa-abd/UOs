/**
 * The things on the tiles of the everyday apps: Camera, Voice Recorder, Clock, Contacts and more.
 * The same grid and light as in app-art.js. Original artwork for Universal OS.
 */
import { ball, circle, fade, mix, rounded, solid } from './light.js';

const gradient = ([define, fill], draw) => `<defs>${define}</defs>${draw(fill)}`;

const camera = (c) => {
  const lens = ball('#8fb4ff', '#27346e', '#080a14', { at: '.38 .3', size: 0.8 });
  return (
    solid(rounded(24.5, 14, 15, 9, 3.6), {
      face: ['#5a6070', '#30343f'],
      side: '#15171c',
      thick: 1,
      strong: 0.2,
      color: c.shade,
    }) +
    solid(rounded(9.5, 18.5, 45, 31.5, 7.5), {
      face: ['#4d5361', '#1e2028'],
      side: '#0c0d11',
      thick: 1.5,
      soft: 1.6,
      strong: 0.36,
      color: c.shade,
      more: '<path d="M9.500 27h45" stroke="#fff" stroke-opacity=".1" stroke-width="1.200"/><rect x="14" y="22" width="6.500" height="2.800" rx="1.400" fill="#ffd34d"/><circle cx="48.500" cy="23.400" r="1.700" fill="#ff5a4d"/>',
    }) +
    solid(circle(32, 35, 11.8), {
      face: ['#ffffff', '#c9cfdb'],
      side: '#7a8194',
      thick: 1,
      soft: 1,
      strong: 0.4,
      color: '#000',
    }) +
    gradient(lens, (fill) => `<circle cx="32" cy="35" r="8.800" fill="${fill}"/>`) +
    '<circle cx="32" cy="35" r="5.200" fill="none" stroke="#a9c0ff" stroke-opacity=".35" stroke-width=".9"/><ellipse cx="29.200" cy="31.400" rx="3" ry="2" fill="#fff" fill-opacity=".85" transform="rotate(-36 29.200 31.400)"/><circle cx="35.200" cy="38.800" r="1.200" fill="#ffb3e6" fill-opacity=".8"/>'
  );
};

const voice = (c) => {
  const holes = [20, 24.5, 29].map((y) => `M27.500 ${y}h.01M32 ${y}h.01M36.500 ${y}h.01`).join('');
  const stand = (down, color) =>
    `<path d="M18.500 30.500v2a13.500 13.500 0 0 0 27 0v-2M32 46v6.500M24.500 53h15" transform="translate(0 ${down})" stroke="${color}"/>`;
  return (
    `<g fill="none" stroke-width="3.600" stroke-linecap="round">${stand(2.6, `${c.shade}38`)}${stand(1.2, c.side)}${stand(0, c.face[0])}</g>` +
    solid(rounded(22.5, 10.5, 19, 30.5, 9.5), {
      face: c.face,
      side: c.side,
      thick: 1.5,
      soft: 1.5,
      strong: 0.34,
      color: c.shade,
      more: `<path d="${holes}" stroke="${mix(c.shade, '#ffffff', 0.35)}" stroke-opacity=".7" stroke-width="2.300" stroke-linecap="round"/>`,
    })
  );
};

const clock = (c) => {
  const marks = Array.from({ length: 12 }, (_, at) => {
    const long = at % 3 === 0;
    return `<path d="M32 ${long ? 14.6 : 14.9}v${long ? 3.4 : 1.6}" transform="rotate(${at * 30} 32 31.500)" stroke="${long ? '#2b2f3a' : '#9aa1b0'}" stroke-width="${long ? 1.9 : 1.3}"/>`;
  }).join('');
  const hand = (path, color, width) =>
    `<path d="${path}" stroke="${color}" stroke-width="${width}"/>`;
  return solid(circle(32, 31.5, 21), {
    face: ['#ffffff', '#dfe4ee'],
    side: '#8b92a4',
    thick: 1.5,
    soft: 1.6,
    strong: 0.4,
    color: c.shade,
    more: `<g stroke-linecap="round" fill="none">${marks}<g transform="translate(0 .9)" opacity=".22">${hand('M32 31.500l-7.800-5.200', '#000', 2.8)}${hand('M32 31.500l8.500-10.500', '#000', 2.4)}</g>${hand('M32 31.500l-7.800-5.200', '#1d2028', 2.8)}${hand('M32 31.500l8.500-10.500', '#1d2028', 2.4)}${hand('M32 35.500V17.500', '#ff7a1a', 1.3)}</g><circle cx="32" cy="31.500" r="2.300" fill="#ff7a1a"/><circle cx="32" cy="31.500" r=".9" fill="#fff"/>`,
  });
};

const contacts = (c) => {
  const tab = (y, color) =>
    `<rect x="47.500" y="${y}" width="6.500" height="8" rx="2" fill="${color}"/>`;
  const [define, sky] = fade('#a9c7ff', '#5d86e8');
  return (
    `<g>${tab(17, '#ff7d6e')}${tab(27.5, '#ffc53d')}${tab(38, '#4fcf7a')}</g>` +
    solid(rounded(11.5, 10.5, 38, 43, 6), {
      face: ['#ffffff', '#e6eaf2'],
      side: '#9aa2b3',
      thick: 1.5,
      soft: 1.6,
      strong: 0.36,
      color: c.shade,
      more: `<defs>${define}<clipPath id="@pp"><circle cx="30.500" cy="27.500" r="10"/></clipPath></defs><circle cx="30.500" cy="27.500" r="10" fill="${sky}"/><g clip-path="url(#@pp)" fill="#fff"><circle cx="30.500" cy="25" r="4"/><path d="M22 39c0-5 3.800-8 8.500-8s8.500 3 8.500 8z"/></g><path d="M22 43.500h17M25.500 48h10" stroke="#b9c0ce" stroke-width="2" stroke-linecap="round"/>`,
    })
  );
};

const stickies = (c) => {
  const note = (x, y, turn, colors, side, lines) =>
    `<g transform="translate(${x} ${y}) rotate(${turn})">${solid(
      'M-13-14.500h26a1.500 1.500 0 0 1 1.500 1.500v18.500L5.500 14.500H-13a1.500 1.500 0 0 1-1.500-1.500v-26a1.500 1.500 0 0 1 1.500-1.500z',
      {
        face: colors,
        side,
        thick: 0.9,
        soft: 1.4,
        strong: 0.3,
        color: c.shade,
        more: `<path d="M14.500 5.500 5.500 14.500V7a1.500 1.500 0 0 1 1.500-1.500z" fill="#000" fill-opacity=".14"/>${lines ? '<path d="M-9.500-8.500h15M-9.500-3h18M-9.500 2.500h11" stroke="#000" stroke-opacity=".32" stroke-width="2" stroke-linecap="round"/>' : ''}`,
      },
    )}</g>`;
  return (
    note(38.5, 27, 10, ['#9be3ff', '#4fb9f5'], '#2787c0') +
    note(27.5, 35, -5, ['#fff3a1', '#ffd84a'], '#cf9b12', true)
  );
};

const fonts = (c) =>
  solid(
    'M23.800 14.500h7.200l12.600 33.500h-6.900l-2.700-7.700H20.600L17.900 48h-6.700zM22.400 35h9.800l-4.900-14.200z',
    {
      face: c.face,
      side: c.side,
      thick: 1.4,
      rule: 'evenodd',
      soft: 1.4,
      strong: 0.34,
      color: c.shade,
    },
  ) +
  solid(
    'M48 27.500c4.300 0 6.800 2.200 6.800 6V48h-4.300v-2.700c-1.100 2-3 3-5.300 3-3.500 0-5.900-2.200-5.900-5.400 0-3.400 2.500-5.300 7-5.600l4-.3v-1.300c0-2-1.100-3-3.200-3-1.700 0-2.800.8-3.100 2.200h-4.200c.3-3.700 3.300-5.900 8.200-5.900zM50.300 40l-3.500.3c-2 .1-3.100 1-3.100 2.400 0 1.400 1.100 2.300 2.800 2.300 2.300 0 3.800-1.500 3.800-3.600z',
    {
      face: ['#ffe08a', '#ffb52e'],
      side: '#b26b00',
      thick: 1.2,
      rule: 'evenodd',
      soft: 1.2,
      strong: 0.34,
      color: c.shade,
    },
  );

const scanner = (c) =>
  solid('M13 21 47 9.500a2.600 2.600 0 0 1 3.300 1.700l.8 2.400-35.500 12z', {
    face: ['#7a8294', '#4a5060'],
    side: '#262a34',
    thick: 1,
    strong: 0.2,
    color: c.shade,
  }) +
  solid(rounded(17.5, 23, 29, 14, 1.5), {
    face: ['#ffffff', '#e8edf6'],
    side: c.side,
    thick: 0.6,
    strong: 0.2,
    color: c.shade,
    more: '<path d="M21.500 27h14M21.500 31h20" stroke="#aab2c2" stroke-width="1.800" stroke-linecap="round"/>',
  }) +
  solid(rounded(9.5, 33, 45, 17, 5), {
    face: ['#ffffff', '#ccd3e0'],
    side: '#7d8598',
    thick: 1.5,
    soft: 1.6,
    strong: 0.36,
    color: c.shade,
    more: '<rect x="14" y="36.200" width="36" height="2.200" rx="1.100" fill="#45e0c0"/><circle cx="47" cy="44.500" r="1.900" fill="#34c06a"/><rect x="15" y="43.200" width="12" height="2.600" rx="1.300" fill="#99a2b5"/>',
  });

const dictionary = (c) =>
  solid(rounded(13.5, 10, 37, 44, 5), {
    face: ['#ff8474', '#c92c33'],
    side: '#7c1219',
    thick: 1.4,
    soft: 1.6,
    strong: 0.36,
    color: c.shade,
    more: '<path d="M19.500 10v44" stroke="#000" stroke-opacity=".16" stroke-width="1.600"/><path d="M16 50.500h34.500" stroke="#fff" stroke-width="3.400"/><path d="M16 50.200h34.500" stroke="#c9ceda" stroke-width=".7"/>',
  }) +
  solid(
    'M33.600 18.500h3.800l7.200 19.500h-4l-1.500-4.400h-7.300L30.300 38h-3.900zM32.900 30.400h5.100l-2.500-7.500z',
    {
      face: ['#ffffff', '#ffe3df'],
      side: '#8c1b22',
      thick: 0.8,
      rule: 'evenodd',
      soft: 0.8,
      strong: 0.3,
    },
  );

const tips = (c) => {
  const glow = ball('#fffbe0', '#ffdf5c', '#ffb01f', { at: '.4 .3', size: 0.75 });
  return (
    solid(rounded(25.8, 43.5, 12.4, 9.5, 3), {
      face: ['#e6e9f0', '#a5adbd'],
      side: '#6c7384',
      thick: 1,
      strong: 0.25,
      color: c.shade,
      more: '<path d="M26 47h12M26 50h12" stroke="#6c7384" stroke-opacity=".6" stroke-width="1"/>',
    }) +
    gradient(glow, (fill) =>
      solid(
        'M32 9.500c8.400 0 14.800 6.200 14.800 14 0 5-2.500 8.700-5.300 11.900-1.900 2.200-2.900 4.200-3.200 6.900a2 2 0 0 1-2 1.800h-8.600a2 2 0 0 1-2-1.800c-.3-2.700-1.300-4.700-3.200-6.900-2.800-3.200-5.300-6.900-5.300-11.900 0-7.800 6.400-14 14.800-14z',
        { face: fill, side: '#d98a06', thick: 1.1, soft: 1.6, strong: 0.34, color: c.shade },
      ),
    ) +
    '<path d="M27.800 27.500l2.900 3.200v10M36.200 27.500l-2.900 3.200v10" fill="none" stroke="#c97a00" stroke-width="1.600" stroke-linecap="round" stroke-linejoin="round"/><ellipse cx="25.800" cy="18.600" rx="4.200" ry="2.700" fill="#fff" fill-opacity=".75" transform="rotate(-42 25.800 18.600)"/>'
  );
};

const maps = (c) => {
  const sheet = (path, face, more) =>
    solid(path, {
      face,
      side: '#8ea39a',
      thick: 1.4,
      soft: 1.2,
      strong: 0.28,
      color: c.shade,
      more,
    });
  const pin = ball('#ff9d8f', '#f0433a', '#b31724', { at: '.38 .3', size: 0.8 });
  return (
    sheet('M11 19.500l14-4.500v33.500l-14 4.500z', ['#f4fbe9', '#d3ecc4']) +
    sheet('M25 15l14 4.500V53l-14-4.500z', ['#ffffff', '#e6efe4']) +
    sheet('M39 19.500L53 15v33.500L39 53z', ['#d6eeff', '#a9d6f7']) +
    '<path d="M13.500 45c5-1 7-4.500 11.500-5.500s8 3.500 14 2.500" fill="none" stroke="#ffc83d" stroke-width="3" stroke-linecap="round"/><path d="M11 30l14-6 14 7 14-5" fill="none" stroke="#fff" stroke-width="2.400" stroke-linejoin="round"/>' +
    gradient(pin, (fill) =>
      solid(
        'M38 10a9.500 9.500 0 0 1 9.500 9.500c0 6.500-6.500 11.500-9.500 18-3-6.500-9.500-11.500-9.500-18A9.500 9.500 0 0 1 38 10z',
        { face: fill, side: '#8d0f1b', thick: 1.1, soft: 1.6, strong: 0.4, color: '#000' },
      ),
    ) +
    '<circle cx="38" cy="19.300" r="3.700" fill="#fff"/>'
  );
};

/** A sheet with a stroke of color, and the brush that made it. */
const drawing = (c) => {
  const stroke = 'M15.500 44.500c5-9 8.500-9 10.500-4.500s6 4.500 11-2';
  return (
    solid(rounded(9, 13, 42, 39, 6), {
      face: ['#ffffff', '#e9ecf4'],
      side: '#a4aabb',
      thick: 1.4,
      soft: 1.4,
      strong: 0.28,
      color: c.shade,
      more: `<g fill="none" stroke-linecap="round" stroke-width="4.600"><path d="M16 27.500c3-6 7.500-7 11-4.500" stroke="#ffc93c"/><path d="${stroke}" stroke="#2f8bff"/></g><circle cx="20" cy="35" r="2.300" fill="#ff5a4d"/>`,
    }) +
    solid(
      'M53.700 9.300a2.900 2.900 0 0 1 1 3.900L43.600 32.800l-5.300-3.100L49.700 10.300a2.900 2.900 0 0 1 4-1z',
      {
        face: ['#ffb45e', '#e8731c'],
        side: '#9c4206',
        thick: 1,
        soft: 1.2,
        strong: 0.34,
        color: c.shade,
      },
    ) +
    solid('M38.300 29.700l5.300 3.100-2 3.500-5.300-3.100z', {
      face: ['#f4f6fb', '#a9b1c2'],
      side: '#6c7384',
      thick: 0.6,
      strong: 0.2,
      color: c.shade,
    }) +
    solid(
      'M36.300 33.200l5.300 3.100c-.6 3.200-3 5.300-7.200 5.900.9-1.900.1-2.800.3-5 .1-1.600.7-2.900 1.600-4z',
      {
        face: ['#4aa0ff', '#1763dc'],
        side: '#0a3c96',
        thick: 0.8,
        strong: 0.3,
        color: c.shade,
      },
    )
  );
};

/** Three steps, one below the other, and the button that does them all. */
const automations = (c) => {
  const colors = ['#ff9f0a', '#30c463', '#ff4f79'];
  const step = (color, at) =>
    solid(rounded(11 + at * 3, 11.5 + at * 13.5, 36, 11, 4.2), {
      face: c.face,
      side: c.side,
      thick: 1.2,
      soft: 1.2,
      strong: 0.28,
      color: c.shade,
      more: `<circle cx="${17 + at * 3}" cy="${17 + at * 13.5}" r="2.700" fill="${color}"/><path d="M${23.5 + at * 3} ${17 + at * 13.5}h${15 - at * 3}" stroke="${c.shade}" stroke-opacity=".3" stroke-width="2.600" stroke-linecap="round"/>`,
    });
  return (
    colors.map(step).join('') +
    solid(circle(44.5, 43.5, 10), {
      face: ['#5fb4ff', '#0a63e6'],
      side: '#083f9c',
      thick: 1.2,
      soft: 1.4,
      strong: 0.4,
      color: '#000',
      more: '<path d="M41.700 38.700v9.600l7.600-4.800z" fill="#fff" stroke="#fff" stroke-width="1.400" stroke-linejoin="round"/>',
    })
  );
};

export const everydayArt = {
  automations,
  drawing,
  maps,
  camera,
  voice,
  clock,
  contacts,
  stickies,
  fonts,
  scanner,
  dictionary,
  tips,
};

export const everydayTiles = {
  automations: ['#8f8bff', '#4b3fd8'],
  drawing: ['#ffffff', '#eceaf4'],
  camera: ['#ffe58a', '#ffb515'],
  voice: ['#ff9a70', '#ea4326'],
  clock: ['#5b6478', '#1d212d'],
  contacts: ['#e8c79c', '#b4834d'],
  stickies: ['#ffffff', '#e8ebf2'],
  fonts: ['#8d97ae', '#4a5268'],
  scanner: ['#9ee7dc', '#1d9d95'],
  dictionary: ['#ffffff', '#ece9e4'],
  tips: ['#ffcf70', '#f59317'],
  maps: ['#a6e88f', '#35ad5c'],
};
