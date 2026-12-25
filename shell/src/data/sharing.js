/** What the Share menu can do with files, by what they are: { path, name, kind, bytes }. */

/** A longer text is no note any more. */
const LONGEST_NOTE = 200_000;
const PICTURE = /\.(png|jpe?g|gif|webp|avif|bmp|svg)$/i;
const TEXT = /\.(txt|md)$/i;
/** So many pictures fit into one note at a time. */
const MOST_PICTURES = 20;

const isFile = ({ kind, bytes }) => kind !== 'folder' && bytes !== undefined;

/** Files can go along with a letter. Folders have to be compressed first. */
export const fitsMail = (files) => files.length > 0 && files.every(isFile);

/** A note takes pictures, or the words of one text. */
export const fitsNote = (files) =>
  fitsMail(files) &&
  ((files.length <= MOST_PICTURES && files.every(({ name }) => PICTURE.test(name))) ||
    (files.length === 1 && TEXT.test(files[0].name) && files[0].bytes <= LONGEST_NOTE));

export const isNoteText = ({ name }) => TEXT.test(name);
