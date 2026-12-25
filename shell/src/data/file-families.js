/** Large groups of files, for headings and for searches. system/src/search uses the same names. */
import { isArchive } from './archives.js';
import { endOf } from './home-files.js';

export const families = {
  folder: 'Folders',
  picture: 'Images',
  video: 'Videos',
  audio: 'Audio',
  pdf: 'PDF Documents',
  document: 'Documents',
  sheet: 'Spreadsheets',
  slides: 'Presentations',
  text: 'Text and Code',
  archive: 'Archives',
  app: 'Applications',
  other: 'Other',
};

const ends = {
  pdf: ['PDF'],
  document: ['DOC', 'DOCX', 'ODT', 'RTF', 'EPUB', 'PAGES', 'MD', 'TXT'],
  sheet: ['XLS', 'XLSX', 'ODS', 'CSV', 'TSV'],
  slides: ['PPT', 'PPTX', 'ODP', 'KEY'],
  picture: ['TIF', 'TIFF', 'HEIC', 'HEIF', 'PSD', 'ICO', 'JXL', 'CR2', 'NEF', 'ARW', 'DNG'],
  video: ['AVI', 'WMV', 'FLV', 'MPG', 'MPEG', '3GP', 'MTS', 'VOB'],
  audio: ['WMA', 'AIFF', 'MID', 'MIDI', 'AMR'],
};
const byEnd = new Map(
  Object.entries(ends).flatMap(([family, list]) => list.map((end) => [end, family])),
);
const byKind = { launcher: 'app', installer: 'app' };

export function familyOf(item) {
  if (item.kind in byKind) return byKind[item.kind];
  const known = byEnd.get(endOf(item.name));
  if (known && item.kind !== 'folder') return known;
  if (item.kind in families) return item.kind;
  return isArchive(item.name) ? 'archive' : 'other';
}
