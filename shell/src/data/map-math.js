/** Where things are on the map: a flat square of 256 pixels that doubles with every zoom step. */
export const TILE = 256;
export const ZOOMS = [2, 19];
/** The map has no poles. */
const TOP = 85.0511;
const rad = (degrees) => (degrees * Math.PI) / 180;

const clamp = (low, value, high) => Math.max(low, Math.min(value, high));
const round = (value) => Math.round(value * 1e6) / 1e6;

/** The place in pixels of the whole world at a zoom step, which may have a fraction. */
export function toPixels({ lat, lon }, zoom) {
  const size = TILE * 2 ** zoom;
  const north = Math.log(Math.tan(Math.PI / 4 + rad(clamp(-TOP, lat, TOP)) / 2));
  return [((lon + 180) / 360) * size, ((1 - north / Math.PI) / 2) * size];
}

export function toPlace([x, y], zoom) {
  const size = TILE * 2 ** zoom;
  const lat = (Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / size))) * 180) / Math.PI;
  // Whoever goes on to the east comes back from the west.
  const lon = ((((x / size) * 360) % 360) + 360) % 360;
  return { lat: round(clamp(-TOP, lat, TOP)), lon: round(lon - 180) };
}

/** The view after a move by some pixels. */
export function moved(view, dx, dy) {
  const [x, y] = toPixels(view, view.zoom);
  return {
    ...toPlace([x + dx, clamp(0, y + dy, TILE * 2 ** view.zoom)], view.zoom),
    zoom: view.zoom,
  };
}

/** Zooms so that the point under the pointer stays there. `at` counts from the middle. */
export function zoomed(view, zoom, [ax, ay] = [0, 0]) {
  const next = clamp(ZOOMS[0], zoom, ZOOMS[1]);
  const under = moved(view, ax, ay);
  return moved({ ...under, zoom: next }, -ax, -ay);
}

/** The pictures for a view: [{ key, tile: [zoom, column, row], x, y, size }], the middle first. */
export function tilesFor(view, width, height) {
  const zoom = clamp(ZOOMS[0], Math.round(view.zoom), ZOOMS[1]);
  const size = TILE * 2 ** (view.zoom - zoom);
  const [cx, cy] = toPixels(view, view.zoom);
  const [left, top] = [cx - width / 2, cy - height / 2];
  const count = 2 ** zoom;
  const list = [];
  for (
    let row = Math.max(0, Math.floor(top / size));
    row < count && row * size < top + height;
    row++
  )
    for (let column = Math.floor(left / size); column * size < left + width; column++)
      list.push({
        key: `${zoom}/${column}/${row}`,
        tile: [zoom, ((column % count) + count) % count, row],
        ...{ x: column * size - left, y: row * size - top, size },
      });
  const far = ({ x, y }) => Math.hypot(x + size / 2 - width / 2, y + size / 2 - height / 2);
  return list.sort((a, b) => far(a) - far(b));
}

/** A view in which all of the places can be seen. */
export function viewOf(places, width, height, most = 16) {
  const at = places.map((place) => toPixels(place, 0));
  const [xs, ys] = [0, 1].map((i) => at.map((point) => point[i]));
  const [left, right, top, bottom] = [
    Math.min(...xs),
    Math.max(...xs),
    Math.min(...ys),
    Math.max(...ys),
  ];
  const fits = Math.min(
    width / Math.max(1e-9, right - left),
    height / Math.max(1e-9, bottom - top),
  );
  const zoom = clamp(ZOOMS[0], Math.log2(fits), most);
  return {
    ...toPlace([(left + right) / 2, (top + bottom) / 2], 0),
    zoom: Math.floor(zoom * 4) / 4,
  };
}

const EARTH = 40_075_016;
/** A round length for the scale: { width in pixels, meters }. */
export function scaleFor({ lat, zoom }, most = 110) {
  const perPixel = (EARTH * Math.cos(rad(lat))) / (TILE * 2 ** zoom);
  const longest = perPixel * most;
  const ten = 10 ** Math.floor(Math.log10(longest));
  const meters = [5, 2, 1].map((step) => step * ten).find((length) => length <= longest);
  return { meters, width: Math.round(meters / perPixel) };
}

export function distance(meters) {
  if (meters < 1000) return `${meters < 100 ? Math.round(meters) : Math.round(meters / 10) * 10} m`;
  const km = meters / 1000;
  return `${km < 20 ? Math.round(km * 10) / 10 : Math.round(km)} km`;
}

export function duration(seconds) {
  const minutes = Math.max(1, Math.round(seconds / 60));
  const hours = Math.floor(minutes / 60);
  if (!hours) return `${minutes} min`;
  return minutes % 60 ? `${hours} h ${minutes % 60} min` : `${hours} h`;
}
