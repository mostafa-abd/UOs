/** Puts into words what system/src/properties.rs found out about a file. */
import { formatBytes } from './home-files.js';

const number = (value, digits = 0) =>
  value.toLocaleString('en-US', { maximumFractionDigits: digits });
const several = (count, word) => `${number(count)} ${word}${count === 1 ? '' : 's'}`;

/** "3.1 MB (3,100,000 bytes)" */
export const exactSize = (bytes) =>
  bytes < 1000 ? formatBytes(bytes) : `${formatBytes(bytes)} (${number(bytes)} bytes)`;

/** What is in folders. The folder itself does not count, `own` says how many were asked about. */
export function contentText({ files, folders }, own) {
  const inside = Math.max(0, folders - own);
  const parts = [several(files, 'file')];
  if (inside) parts.push(several(inside, 'folder'));
  return parts.join(', ');
}

/** "3 pictures, 1 folder", the most first. */
export function kindsText(items) {
  const names = { picture: 'picture', audio: 'song', video: 'film', folder: 'folder', app: 'app' };
  const counts = new Map();
  for (const { kind } of items) {
    const name = names[kind] ?? 'file';
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  const sorted = [...counts].sort((a, b) => b[1] - a[1]);
  return sorted.map(([name, count]) => several(count, name)).join(', ');
}

/** 3725 seconds are "1:02:05". */
export function clock(seconds) {
  const all = Math.round(seconds);
  const two = (value) => String(value).padStart(2, '0');
  const [hours, minutes] = [Math.floor(all / 3600), Math.floor(all / 60) % 60];
  return hours ? `${hours}:${two(minutes)}:${two(all % 60)}` : `${minutes}:${two(all % 60)}`;
}

const codecs = {
  h264: 'H.264',
  hevc: 'HEVC',
  av1: 'AV1',
  vp9: 'VP9',
  vp8: 'VP8',
  mpeg4: 'MPEG-4',
  aac: 'AAC',
  mp3: 'MP3',
  opus: 'Opus',
  vorbis: 'Vorbis',
  flac: 'FLAC',
  alac: 'Apple Lossless',
  ac3: 'Dolby Digital',
  eac3: 'Dolby Digital Plus',
};
const codec = (name) => codecs[name] ?? (/^pcm_/.test(name) ? 'PCM' : name.toUpperCase());

/** "2026:08:15 14:03:20", as cameras write it, in the way of all other dates. */
function cameraDate(text) {
  const date = new Date(text.replace(/^(\d+):(\d+):(\d+) /, '$1-$2-$3T'));
  return Number.isNaN(date.getTime())
    ? null
    : date.toLocaleString('en-US', { dateStyle: 'long', timeStyle: 'short' });
}

const degrees = (value, [plus, minus]) =>
  `${Math.abs(value).toFixed(5)}° ${value < 0 ? minus : plus}`;

/** Rows of [name, value] about a picture, a song or a film. Nothing is there without a value. */
export function mediaRows(about) {
  const { width, height, seconds, bitrate, frames, film, sound, channels, samples } = about;
  const { title, artist, album, composer, genre, date, track, maker, model, taken, lens } = about;
  const { exposure, aperture, iso, focal, latitude, longitude } = about;
  const named =
    model && maker && !model.toLowerCase().startsWith(maker.toLowerCase().split(' ')[0]);
  const shot = [
    exposure && (exposure < 0.3 ? `1/${Math.round(1 / exposure)} s` : `${number(exposure, 1)} s`),
    aperture && `f/${number(aperture, 1)}`,
    iso && `ISO ${iso}`,
    focal && `${number(focal, 1)} mm`,
  ];
  const tone = [
    sound && codec(sound),
    { 1: 'mono', 2: 'stereo' }[channels] ?? (channels && `${channels} channels`),
    samples && `${number(samples / 1000, 1)} kHz`,
  ];
  const isThere = (list) => list.filter(Boolean).join(' · ');
  return [
    ['Title', title],
    ['Artist', artist],
    ['Album', album],
    ['Composer', composer],
    ['Track', track],
    ['Genre', genre],
    ['Year', date],
    ['Length', seconds && clock(seconds)],
    ['Dimensions', width && height && `${number(width)} × ${number(height)} pixels`],
    ['Video', isThere([film && codec(film), film && frames && `${number(frames, 2)} per second`])],
    ['Sound', isThere(tone)],
    ['Bit rate', bitrate && `${number(bitrate / 1000)} kbit/s`],
    ['Taken', taken && cameraDate(taken)],
    ['Camera', named ? `${maker} ${model}` : (model ?? maker)],
    ['Lens', lens],
    ['Exposure', isThere(shot)],
    [
      'Place',
      typeof latitude === 'number' && typeof longitude === 'number'
        ? `${degrees(latitude, 'NS')}, ${degrees(longitude, 'EW')}`
        : null,
    ],
  ].filter(([, value]) => value);
}

/* ---------- Rights ---------- */

/** What a digit of the rights allows: nothing, to look, or to change. */
export const levelOf = (mode, place) => {
  const digit = (mode >> (place * 3)) & 7;
  return digit & 2 ? 'change' : digit & 4 ? 'look' : 'none';
};
export const canStart = (mode) => Boolean(mode & 0o100);

/** The digits for { owner, group, others } and whether the file may be started, as "644". */
export function modeOf({ owner, group, others, start, folder }) {
  const digit = (level) => {
    const base = { none: 0, look: 4, change: 6 }[level];
    return base && (folder || start) ? base + 1 : base;
  };
  return [owner, group, others].map(digit).join('');
}

/** What somebody pasted is compared with every checksum. Null while there is nothing to compare. */
export function compareSum(text, sums) {
  const wanted = text.replace(/[\s:]/g, '').toLowerCase();
  if (!/^[0-9a-f]{32,}$/.test(wanted)) return null;
  return Object.values(sums).includes(wanted);
}
