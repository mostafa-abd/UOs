/**
 * Places and ways, from the free services around OpenStreetMap (data under the ODbL). They get
 * what was typed, and nothing is asked while someone is still typing.
 */
import { call } from '../core/system.js';

const SEARCH = 'https://nominatim.openstreetmap.org';
const WAYS = 'https://routing.openstreetmap.de';
export const modes = {
  car: ['Car', 'driving'],
  bike: ['Bicycle', 'biking'],
  foot: ['On foot', 'walking'],
};

const isPlace = ({ lat, lon }) => Math.abs(lat) <= 90 && Math.abs(lon) <= 180;

/** A place of Nominatim as { name, more, lat, lon, box }. */
export function readPlace({ name, display_name: full = '', lat, lon, boundingbox: box }) {
  const words = full.split(', ');
  const title = name || words[0];
  const more = words[0] === title ? words.slice(1) : words;
  const [south, north, west, east] = (box ?? []).map(Number);
  const place = { name: title, more: more.join(', '), lat: Number(lat), lon: Number(lon) };
  if ([south, north, west, east].every(Number.isFinite))
    place.box = [
      { lat: south, lon: west },
      { lat: north, lon: east },
    ];
  return place;
}

/** "30.05, 31.23" is a place too. */
export function readNumbers(text) {
  const [, lat, lon] =
    /^\s*(-?\d{1,2}(?:\.\d+)?)\s*[,;\s]\s*(-?\d{1,3}(?:\.\d+)?)\s*$/.exec(text) ?? [];
  const place = { lat: Number(lat), lon: Number(lon) };
  return lat && isPlace(place) ? { name: `${lat}, ${lon}`, more: '', ...place } : null;
}

/** A link of the kind "geo:30.05,31.23?z=12", or with words: "geo:0,0?q=Cairo". */
export function readLink(link) {
  const [, place, query = ''] = /^geo:([^?;]*)[^?]*\??(.*)$/i.exec(link) ?? [];
  const more = new URLSearchParams(query);
  // "q=30.05,31.23(Home)" names a place that has been given.
  const [, words = '', label = ''] = /^([^(]*)(?:\((.*)\))?$/.exec(more.get('q') ?? '') ?? [];
  const found = readNumbers(words) ?? (words.trim() ? null : readNumbers(place ?? ''));
  if (found) {
    const zoom = Math.min(19, Math.max(2, Number(more.get('z')) || 15));
    return { place: { ...found, name: label || found.name }, zoom };
  }
  return words.trim() ? { words: words.trim() } : null;
}

async function ask(url) {
  const { status, text } = await call('web.fetch', url);
  if (status !== 200) throw new Error(`The map service answered ${status}`);
  return JSON.parse(text);
}

const language = { format: 'jsonv2', 'accept-language': 'en' };

/** `near` is the part of the map that is shown: places in it come first. */
export async function findPlaces(words, near) {
  const numbers = readNumbers(words);
  if (numbers) return [numbers];
  const query = new URLSearchParams({ ...language, q: words, limit: 12 });
  if (near) query.set('viewbox', near.flatMap(({ lat, lon }) => [lon, lat]).join(','));
  return (await ask(`${SEARCH}/search?${query}`)).map(readPlace).filter(isPlace);
}

/** What is at a point of the map. */
export async function placeAt({ lat, lon }, zoom) {
  const query = new URLSearchParams({
    ...language,
    lat,
    lon,
    zoom: Math.min(18, Math.round(zoom)),
  });
  const answer = await ask(`${SEARCH}/reverse?${query}`);
  const point = { name: `${lat.toFixed(5)}, ${lon.toFixed(5)}`, more: '', lat, lon };
  return answer.error ? point : { ...readPlace(answer), lat, lon, box: undefined };
}

const TURNS = {
  left: 'Turn left',
  right: 'Turn right',
  'slight left': 'Keep left',
  'slight right': 'Keep right',
  'sharp left': 'Turn sharp left',
  'sharp right': 'Turn sharp right',
  straight: 'Continue straight ahead',
  uturn: 'Turn around',
};

/** What to do at one step of a way. */
export function stepText({ maneuver: { type, modifier, exit }, name, ref }) {
  // A name can be written from right to left, so it is kept apart from the words around it.
  const road = name || ref ? `\u2068${name || ref}\u2069` : '';
  const onto = road ? ` onto ${road}` : '';
  if (type === 'depart') return road ? `Start on ${road}` : 'Start';
  if (type === 'arrive') return 'You have arrived';
  if (type.startsWith('roundabout') || type.startsWith('rotary'))
    return `${exit ? `Take exit ${exit} of the roundabout` : 'Go through the roundabout'}${onto}`;
  if (type === 'merge') return `Join${road ? ` ${road}` : ' the road'}`;
  if (type === 'on ramp') return `Take the ramp${onto}`;
  if (type === 'off ramp') return `Take the exit${onto}`;
  if (type === 'new name') return `Proceed${onto}`;
  return `${TURNS[modifier] ?? 'Proceed'}${onto}`;
}

/** The answer of the router as { meters, seconds, line: [[lon, lat]…], steps }. */
export function readWay({ code, routes }) {
  if (code !== 'Ok' || !routes?.length) throw new Error('No route was found between these places');
  const [{ distance, duration, geometry, legs }] = routes;
  const steps = legs
    .flatMap((leg) => leg.steps)
    .map((step) => ({
      text: stepText(step),
      meters: step.distance,
      lon: step.maneuver.location[0],
      lat: step.maneuver.location[1],
    }));
  return { meters: distance, seconds: duration, line: geometry.coordinates, steps };
}

export async function findWay(from, to, mode) {
  const points = [from, to].map(({ lat, lon }) => `${lon},${lat}`).join(';');
  const url = `${WAYS}/routed-${mode}/route/v1/${modes[mode][1]}/${points}?overview=full&geometries=geojson&steps=true`;
  const { status, text } = await call('web.fetch', url);
  // The router says with 400 that there is no way.
  if (status !== 200 && status !== 400) throw new Error(`The route service answered ${status}`);
  return readWay(JSON.parse(text));
}
