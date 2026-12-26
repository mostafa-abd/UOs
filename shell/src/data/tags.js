/**
 * The tags that files can have: { id, name, color }. On Universal OS itself the computer keeps them,
 * see system/src/tags. Anywhere else they are samples until the page closes.
 *
 * A file has a list of ids. One that begins with "=" is a tag that another desktop wrote there, and
 * the rest of it is its name.
 */
import { call, system } from '../core/system.js';

/** By id: the name of the color, and the color. */
export const tagColors = {
  red: ['Red', '#ff4b42'],
  orange: ['Orange', '#ff9a0a'],
  yellow: ['Yellow', '#ffcc02'],
  green: ['Green', '#33c759'],
  blue: ['Blue', '#0a84ff'],
  purple: ['Purple', '#af52de'],
  gray: ['Gray', '#8e8e93'],
  none: ['No Color', ''],
};

/** The tags that everybody has at first. Their ids are those of their colors. */
const given = ['red', 'orange', 'yellow', 'green', 'blue', 'purple'];
let list = given.map((id) => ({ id, name: tagColors[id][0], color: id }));
let nextId = 1;

const listeners = [];
/** Hears when a tag was made, changed or deleted. */
export const onTagsChange = (listener) => listeners.push(listener);
function accept(next) {
  list = next;
  listeners.forEach((listener) => listener());
}

export const allTags = () => list;
export const tagOf = (id) =>
  list.find((tag) => tag.id === id) ??
  (id.startsWith('=') ? { id, name: id.slice(1), color: 'none' } : null);
/** The tags of a file. */
export const tagsOf = (item) => (item.tags ?? []).map(tagOf).filter(Boolean);
export const colorOf = ({ color }) => tagColors[color]?.[1] ?? '';
/** Whether a name is still one of ours, which can be shown in another language. */
export const isGivenName = ({ id, name }) => given.includes(id) && tagColors[id][0] === name;

/** The tag of a file that comes first in the list, which decides where it is sorted. */
export function firstTag(item) {
  const own = tagsOf(item);
  return list.find((tag) => own.includes(tag)) ?? own[0] ?? null;
}
/** Its place in the list, or null without a tag. What only others know comes last. */
export function tagPlace(item) {
  const tag = firstTag(item);
  if (!tag) return null;
  const place = list.indexOf(tag);
  return place < 0 ? list.length : place;
}

export async function loadTags() {
  if (system) accept(await call('tags.list'));
}

const isSame = (one, other) => one.toLocaleLowerCase() === other.toLocaleLowerCase();

/** Changes a tag, or makes a new one when `id` is empty. Returns it. */
export async function saveTag(id, name, color) {
  const wanted = name.trim();
  if (system) accept(await call('tags.save', id, wanted, color));
  else {
    if (list.some((tag) => tag.id !== id && isSame(tag.name, wanted)))
      throw new Error('There is already a tag with this name');
    const next = { id: id || `own${nextId++}`, name: wanted, color };
    accept(id ? list.map((tag) => (tag.id === id ? next : tag)) : [...list, next]);
  }
  return list.find((tag) => isSame(tag.name, wanted));
}

/** Takes a tag away, also from all files that have it. */
export async function removeTag(id) {
  accept(system ? await call('tags.remove', id) : list.filter((tag) => tag.id !== id));
}

/* ---------- Disks without a place for tags ---------- */

const hearers = [];
/** Hears the path of an item whose disk cannot hold tags, so that only this computer knows them. */
export const onKeptApart = (listener) => hearers.push(listener);
export const keptApart = (path) => hearers.forEach((listener) => listener(path));
