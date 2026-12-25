/**
 * Which items of a folder are chosen: { refs, lead, anchor }. The lead is the last one that was
 * clicked. It is the one that Quick Look and the preview show. A row of items is counted from the
 * anchor.
 */
export const nothing = { refs: [], lead: null, anchor: null };
export const only = (ref) => (ref ? { refs: [ref], lead: ref, anchor: ref } : nothing);

const folderOf = (ref) => ref?.split('/')[0];

/** The new selection after a click. `order` holds all items of the folder as they are shown. */
export function click(now, ref, { add, range }, order) {
  // Items are only chosen together when they are in the same folder, or shown in one list.
  const isTogether = folderOf(now.lead) === folderOf(ref) || order.includes(now.lead);
  if ((!add && !range) || !isTogether) return only(ref);
  if (range) {
    const ends = [order.indexOf(now.anchor), order.indexOf(ref)].sort((a, b) => a - b);
    if (ends[0] < 0) return only(ref);
    return { refs: order.slice(ends[0], ends[1] + 1), lead: ref, anchor: now.anchor };
  }
  if (!now.refs.includes(ref)) return { refs: [...now.refs, ref], lead: ref, anchor: ref };
  const refs = now.refs.filter((other) => other !== ref);
  return refs.length ? { refs, lead: refs.at(-1), anchor: refs.at(-1) } : nothing;
}

/** What is left of a selection when items are gone. */
export function keepOnly(now, isThere) {
  const refs = now.refs.filter(isThere);
  if (refs.length === now.refs.length) return now;
  const stays = (ref) => (refs.includes(ref) ? ref : (refs.at(-1) ?? null));
  return { refs, lead: stays(now.lead), anchor: stays(now.anchor) };
}

/** Everything that is shown and was not chosen. */
export function invert(now, order) {
  const refs = order.filter((ref) => !now.refs.includes(ref));
  return refs.length ? { refs, lead: refs.at(-1), anchor: refs[0] } : nothing;
}
