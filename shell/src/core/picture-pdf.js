/** Makes a PDF of pictures, one on each page. The pictures come as JPEG files. */

const A4 = [595, 842];
const EDGE = 28;
const ascii = (text) => Uint8Array.from(text, (letter) => letter.charCodeAt(0));

/** The size of a page: A4, lying for a wide picture, and the picture in its middle. */
export function pageFor(width, height) {
  const page = width > height ? [A4[1], A4[0]] : A4;
  const scale = Math.min((page[0] - 2 * EDGE) / width, (page[1] - 2 * EDGE) / height, 1.5);
  const size = [width * scale, height * scale];
  return { page, size, at: [(page[0] - size[0]) / 2, (page[1] - size[1]) / 2] };
}

/**
 * `pictures` is a list of { bytes, width, height }, with a `sheet` like the one of pageFor when a
 * page has a size of its own. Returns the bytes of the file.
 */
export function pdfOf(pictures) {
  const parts = [];
  const places = [];
  let length = 0;
  const write = (part) => {
    const bytes = typeof part === 'string' ? ascii(part) : part;
    parts.push(bytes);
    length += bytes.length;
  };
  const object = (number, ...content) => {
    places[number] = length;
    write(`${number} 0 obj\n`);
    content.forEach(write);
    write('\nendobj\n');
  };
  // The second line says that the file is no text.
  write('%PDF-1.4\n%\xe2\xe3\xcf\xd3\n');
  object(1, '<< /Type /Catalog /Pages 2 0 R >>');
  const pages = pictures.map((_, at) => `${3 + at * 3} 0 R`);
  object(2, `<< /Type /Pages /Count ${pictures.length} /Kids [${pages.join(' ')}] >>`);
  pictures.forEach(({ bytes, width, height, sheet }, at) => {
    const first = 3 + at * 3;
    const { page, size, at: place } = sheet ?? pageFor(width, height);
    const [wide, high, x, y] = [...size, ...place].map((number) => number.toFixed(2));
    const lines = `q ${wide} 0 0 ${high} ${x} ${y} cm /P Do Q`;
    object(
      first,
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${page.join(' ')}] /Resources << /XObject << /P ${first + 2} 0 R >> >> /Contents ${first + 1} 0 R >>`,
    );
    object(first + 1, `<< /Length ${lines.length} >>\nstream\n${lines}\nendstream`);
    object(
      first + 2,
      `<< /Type /XObject /Subtype /Image /Width ${width} /Height ${height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${bytes.length} >>\nstream\n`,
      bytes,
      '\nendstream',
    );
  });
  const table = length;
  const count = 3 + pictures.length * 3;
  const line = (at) => `${String(places[at]).padStart(10, '0')} 00000 n \n`;
  write(`xref\n0 ${count}\n0000000000 65535 f \n`);
  for (let at = 1; at < count; at++) write(line(at));
  write(`trailer\n<< /Size ${count} /Root 1 0 R >>\nstartxref\n${table}\n%%EOF\n`);
  const file = new Uint8Array(length);
  let at = 0;
  for (const part of parts) {
    file.set(part, at);
    at += part.length;
  }
  return file;
}
