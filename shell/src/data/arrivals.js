/**
 * Answers that come later, such as lists and pages of the stores. A window asks for one while it is
 * drawn, gets what is known so far, and is drawn again when the answer is there.
 */
const known = new Map();
let onArrival = () => {};
export const listenForArrivals = (listener) => (onArrival = listener);

/** { value, error, loading }. Asks only once, and again after `forgetArrivals`. */
export function arriving(key, load) {
  if (!known.has(key)) {
    const entry = { loading: true };
    known.set(key, entry);
    load()
      .then(
        (value) => Object.assign(entry, { value, loading: false }),
        (error) => Object.assign(entry, { error, loading: false }),
      )
      .then(() => known.get(key) === entry && onArrival(key));
  }
  return known.get(key);
}

/** What is known already, without asking. */
export const arrived = (key) => known.get(key)?.value;

/** Forgets the answers whose key starts like this, or only the failures. */
export function forgetArrivals(start = '', { failed = false } = {}) {
  for (const [key, { error }] of known)
    if (key.startsWith(start) && (!failed || error)) known.delete(key);
}
