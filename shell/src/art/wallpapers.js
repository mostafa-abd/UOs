import { call, system } from '../core/system.js';
import { drawFolds } from './folds.js';
import { landscapes } from './landscapes.js';

const paint = (context, colors, x0, y0, x1, y1) => {
  const gradient = context.createLinearGradient(x0, y0, x1, y1);
  colors.forEach((color, i) => gradient.addColorStop(i / (colors.length - 1), color));
  context.fillStyle = gradient;
};

/** Layered waves, each one lit along its crest. */
function drawWaves(canvas, width, height, { sky, layers }) {
  canvas.width = width;
  canvas.height = height;
  // Nothing shines through, and knowing that makes every frame cheaper to draw.
  const context = canvas.getContext('2d', { alpha: false });
  paint(context, sky, 0, 0, width * 0.4, height);
  context.fillRect(0, 0, width, height);
  layers.forEach((colors, i) => {
    const base = height * (0.28 + i * 0.15);
    context.beginPath();
    context.moveTo(0, height);
    for (let x = 0; x <= width; x += 4) {
      const u = x / width;
      context.lineTo(
        x,
        base + Math.sin(u * 4.2 + i * 1.5) * height * 0.09 + Math.sin(u * 8 - i) * height * 0.02,
      );
    }
    context.lineTo(width, height);
    paint(context, colors, 0, base - height * 0.1, width * 0.3, height);
    context.shadowColor = '#0006';
    context.shadowBlur = width * 0.02;
    context.fill();
  });
}

const waves = (light, dark) => (canvas, w, h, isDark) =>
  drawWaves(canvas, w, h, isDark ? dark : light);

export const wallpapers = {
  dunes: { name: 'Dunes', draw: drawFolds },
  tide: {
    name: 'Tide',
    draw: waves(
      {
        sky: ['#8fd0f5', '#2f7fd8'],
        layers: [
          ['#7cc4f2', '#2a6fd0'],
          ['#4c9fe8', '#1a4fae'],
          ['#bfe6fb', '#3a86dc'],
          ['#2c6fce', '#0d2f7a'],
        ],
      },
      {
        sky: ['#0d2148', '#050b1c'],
        layers: [
          ['#17386f', '#0a1a3a'],
          ['#1f4d93', '#0a1a3a'],
          ['#2a5fa8', '#0c2048'],
          ['#12305f', '#050d20'],
        ],
      },
    ),
  },
  bloom: {
    name: 'Bloom',
    draw: waves(
      {
        sky: ['#ffd9a8', '#f58fa8'],
        layers: [
          ['#ffb08a', '#e85d7f'],
          ['#f98aa8', '#a24fc0'],
          ['#d9a0f0', '#6b4fd0'],
          ['#7f6be8', '#2b2f8f'],
        ],
      },
      {
        sky: ['#3a1a35', '#120a1e'],
        layers: [
          ['#6b2a45', '#2a1030'],
          ['#6a2f6e', '#241040'],
          ['#4a3590', '#1a1245'],
          ['#2c2a6e', '#0c0c28'],
        ],
      },
    ),
  },
  meadow: {
    name: 'Meadow',
    draw: waves(
      {
        sky: ['#bfe6ff', '#6fb8f0'],
        layers: [
          ['#a8d8c8', '#4f9f90'],
          ['#8fd080', '#3f9450'],
          ['#b8e070', '#4fa040'],
          ['#5fb050', '#1f6a35'],
        ],
      },
      {
        sky: ['#10243a', '#081220'],
        layers: [
          ['#1c4a4a', '#0a2228'],
          ['#1f5238', '#0a2418'],
          ['#2f6a30', '#0c2a14'],
          ['#143f22', '#06180c'],
        ],
      },
    ),
  },
  ...landscapes,
};

const thumbnails = new Map();

/* ---------- A picture of the user ---------- */

const OWN_KEY = 'universal-os-wallpaper';
/** Whether the file has this picture too. */
const KEPT_KEY = 'universal-os-wallpaper-kept';
/** The widest screen that the wallpaper is drawn for. */
const LARGEST = 1920;
let own = null;
/** The picture could not be read this time. */
let isMissing = false;

/** Fills the canvas and cuts off what is too much, from the middle. */
export function drawPicture(canvas, width, height, picture) {
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d', { alpha: false });
  // Black until the picture is ready, which is a moment after the start.
  if (!picture) return;
  const scale = Math.max(width / picture.naturalWidth, height / picture.naturalHeight);
  const [w, h] = [picture.naturalWidth * scale, picture.naturalHeight * scale];
  context.imageSmoothingQuality = 'high';
  context.drawImage(picture, (width - w) / 2, (height - h) / 2, w, h);
}

const ownWallpaper = {
  name: 'Your Picture',
  own: true,
  draw: (canvas, width, height, dark) =>
    isMissing
      ? wallpapers.dunes.draw(canvas, width, height, dark)
      : drawPicture(canvas, width, height, own),
};

export const getWallpaper = (id) =>
  id === 'own' ? ownWallpaper : (wallpapers[id] ?? wallpapers.dunes);
export const hasOwnWallpaper = () => Boolean(own);

export async function pictureFrom(address) {
  const picture = new Image();
  picture.src = address;
  await picture.decode();
  return picture;
}

async function open(address) {
  own = await pictureFrom(address);
  isMissing = false;
  thumbnails.delete('own-false');
}

/** The picture as a file of the user, like everything else that is kept: core/saved.js. */
const keepFile = (address) =>
  call('saved.keepWallpaper', address.split(',')[1]).then(
    () => localStorage.setItem(KEPT_KEY, 'yes'),
    () => localStorage.removeItem(KEPT_KEY),
  );

/** The first versions of the system look for it only here, so it is there after going back. */
function keepInBrowser(address) {
  try {
    localStorage.setItem(OWN_KEY, address);
    localStorage.setItem(KEPT_KEY, 'yes');
  } catch {
    // There is too little room in the storage. The file is enough for this version.
    localStorage.removeItem(OWN_KEY);
  }
}

/** Opens the picture that was chosen earlier, and says whether there is one. */
export async function loadOwnWallpaper() {
  try {
    await findOwnWallpaper();
  } catch (error) {
    isMissing = true;
    throw error;
  }
  return hasOwnWallpaper();
}

async function findOwnWallpaper() {
  let address = localStorage.getItem(OWN_KEY);
  if (!address && system) {
    const picture = await call('saved.wallpaper');
    if (picture) {
      address = `data:image/jpeg;base64,${picture}`;
      keepInBrowser(address);
    }
  } else if (address && system && !localStorage.getItem(KEPT_KEY)) keepFile(address);
  if (address) await open(address);
}

/** Keeps a copy in the size of a screen, so the file itself can be moved or deleted. */
export async function setOwnWallpaper(address) {
  const picture = await pictureFrom(address);
  const { naturalWidth: width, naturalHeight: height } = picture;
  const scale = Math.min(1, LARGEST / Math.min(width, height * 1.6));
  const canvas = document.createElement('canvas');
  drawPicture(canvas, Math.round(width * scale), Math.round(height * scale), picture);
  const copy = canvas.toDataURL('image/jpeg', 0.88);
  if (system) keepFile(copy);
  try {
    localStorage.setItem(OWN_KEY, copy);
  } catch (error) {
    // The file is enough, and an old picture may not come back in its place.
    localStorage.removeItem(OWN_KEY);
    if (!system) throw error;
  }
  await open(copy);
}

/** Draws every preview before it is needed, one at a time so nothing has to wait. */
export async function prepareThumbnails() {
  for (const id of Object.keys(wallpapers))
    for (const dark of [false, true]) {
      thumbnail(id, dark);
      await new Promise((resolve) => setTimeout(resolve, 60));
    }
}

/** Small previews are drawn once and reused as data URLs. */
export function thumbnail(id, dark = false) {
  // A picture is the same by day and by night.
  const key = `${id}-${dark && id !== 'own'}`;
  if (!thumbnails.has(key)) {
    const canvas = document.createElement('canvas');
    getWallpaper(id).draw(canvas, 320, 200, dark);
    thumbnails.set(key, canvas.toDataURL('image/jpeg', 0.86));
  }
  return thumbnails.get(key);
}
