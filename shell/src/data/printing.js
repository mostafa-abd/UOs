/** Words for paper, and which files can be printed. */

/** Name, and how much higher than wide. */
const papers = {
  A3: ['A3', 420 / 297],
  A4: ['A4', 297 / 210],
  A5: ['A5', 210 / 148],
  A6: ['A6, postcard', 148 / 105],
  Letter: ['US Letter', 11 / 8.5],
  Legal: ['US Legal', 14 / 8.5],
  Executive: ['US Executive', 10.5 / 7.25],
  B5: ['B5', 257 / 182],
  '4x6': ['Photo 10 × 15 cm', 6 / 4],
  '5x7': ['Photo 13 × 18 cm', 7 / 5],
  EnvDL: ['Envelope DL', 220 / 110],
  EnvC5: ['Envelope C5', 229 / 162],
  Env10: ['Envelope No. 10', 9.5 / 4.125],
};

export const PDF_PAPERS = ['A4', 'Letter', 'A3', 'A5', 'Legal'];

const known = (id) => papers[id.split('.')[0]];
/** Printers know some papers twice, once up to the edge. */
export const paperName = (id) =>
  (known(id)?.[0] ?? id.replace(/^\w+?_/, '').replaceAll('_', ' ')) +
  (/borderless|fullbleed/i.test(id) ? ', to the edge' : '');
export const paperShape = (id) => known(id)?.[1] ?? papers.A4[1];

/** The usual papers first, as there can be fifty of them. */
export function sortedPapers(ids) {
  const order = Object.keys(papers);
  const place = (id) => (known(id) ? order.indexOf(id.split('.')[0]) : order.length);
  return ids.toSorted((a, b) => place(a) - place(b));
}

const TEXT = /\.(txt|md|log|csv|json|xml|ya?ml|ini|conf|css|js|ts|py|rs|c|h|cpp|java|sh|html?)$/i;

/** What a file is on paper: "pdf", "picture", "text", or nothing when another app has to print it. */
export function paperKind({ name = '', kind } = {}) {
  if (/\.pdf$/i.test(name)) return 'pdf';
  if (kind === 'picture' && !/\.(heic|raw|cr2|nef|arw|dng)$/i.test(name)) return 'picture';
  if (kind === 'text' || TEXT.test(name)) return 'text';
  return '';
}

/** "Letter.txt" as a PDF is "Letter.pdf". */
export const pdfName = (title) => `${title.replace(/\.[A-Za-z0-9]{1,5}$/, '') || 'Document'}.pdf`;

/** How a cartridge is painted, and its level in words. */
export function inkLook({ percent, colors }) {
  const paint =
    colors.length > 1 ? `linear-gradient(90deg, ${colors.join(', ')})` : (colors[0] ?? '#8e8e93');
  const low = percent != null && percent <= 10;
  return { paint, low, text: percent == null ? 'Partly full' : `${percent}%${low ? ', low' : ''}` };
}

export const printerStates = { ready: 'Ready', prints: 'Printing…', stopped: 'Paused' };
export const jobStates = {
  waits: 'Waiting',
  held: 'On hold',
  prints: 'Printing…',
  stopped: 'Paused',
};

/** Which way a printer that was found is reached, and whether it can be used at once. */
export function offerText({ model, name, place, way, driverless }) {
  const parts = [];
  if (model && model !== name) parts.push(model);
  if (place) parts.push(place);
  parts.push(way === 'cable' ? 'Connected by cable' : 'In your network');
  if (!driverless) parts.push('Needs a driver of its own');
  return parts.join(' · ');
}
