/** Reads and writes pictures through the bridge, for the editor of Photos and for converting. */
import { call } from '../core/system.js';
import { fileChanged } from './home-files.js';

/** Formats that the browser can write: name, type, and the end of a file. */
export const formats = {
  jpg: ['JPEG', 'image/jpeg'],
  png: ['PNG', 'image/png'],
  webp: ['WebP', 'image/webp'],
  pdf: ['PDF', 'application/pdf'],
};

export const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);
export const baseOf = (path) => nameOf(path).replace(/(.)\.[^.]*$/, '$1');
/** The format in which a picture can be saved again, or null. */
export function formatOf(path) {
  const end = /\.([a-z]+)$/i.exec(nameOf(path))?.[1].toLowerCase();
  return { jpg: 'jpg', jpeg: 'jpg', png: 'png', webp: 'webp' }[end] ?? null;
}

/** The name of a new picture. Without an end that can be written it becomes a PNG file. */
export const withPictureEnd = (name) => (formatOf(name) ? name : `${name}.png`);

const types = { svg: 'image/svg+xml', gif: 'image/gif', bmp: 'image/bmp', avif: 'image/avif' };

export const bytesOf = (text) => Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));

/** The picture, standing upright, ready to be drawn. */
export async function readPicture(path) {
  const end = /\.([a-z]+)$/i.exec(nameOf(path))?.[1].toLowerCase();
  const type = formats[formatOf(path)]?.[1] ?? types[end] ?? '';
  const file = new Blob([bytesOf(await call('files.picture', path))], { type });
  if (end !== 'svg') return createImageBitmap(file);
  // A drawing has no dots of its own.
  const image = new Image();
  image.src = URL.createObjectURL(file);
  await image.decode().finally(() => setTimeout(() => URL.revokeObjectURL(image.src), 5000));
  const scale = Math.max(1, 1600 / Math.max(image.width, image.height));
  const canvas = document.createElement('canvas');
  Object.assign(canvas, { width: image.width * scale, height: image.height * scale });
  canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
  return canvas;
}

/** A canvas as a file. JPEG knows no holes, so they become white. */
export async function fileOf(canvas, format, quality = 0.92) {
  let source = canvas;
  if (format === 'jpg') {
    source = document.createElement('canvas');
    Object.assign(source, { width: canvas.width, height: canvas.height });
    const ink = source.getContext('2d', { alpha: false });
    ink.fillStyle = '#fff';
    ink.fillRect(0, 0, canvas.width, canvas.height);
    ink.drawImage(canvas, 0, 0);
  }
  const type = formats[format][1];
  const file = source.convertToBlob
    ? await source.convertToBlob({ type, quality }).catch(() => null)
    : await new Promise((done) => source.toBlob(done, type, quality));
  if (!file) throw new Error('This picture is too large to be saved');
  return file;
}

/** As text for the bridge. */
export async function packed(file) {
  const reader = new FileReader();
  await new Promise((done, stop) => {
    Object.assign(reader, { onload: done, onerror: () => stop(reader.error) });
    reader.readAsDataURL(file);
  });
  return reader.result.slice(reader.result.indexOf(',') + 1);
}

export async function savePicture(path, canvas) {
  await call('pictures.save', path, await packed(await fileOf(canvas, formatOf(path))));
  fileChanged(path);
}

export async function revertPicture(path) {
  await call('pictures.revert', path);
  fileChanged(path);
}

/** Writes a new file beside `path` and returns its path. */
export const addPicture = async (path, name, file) =>
  call('pictures.add', path, name, await packed(file));
