/**
 * Whether something of the moment `time` is younger than `limit`, both in milliseconds. A time that
 * lies ahead was written while the clock was wrong. It says nothing, so it is not fresh.
 */
export function isFresh(time, limit, now = Date.now()) {
  const age = now - time;
  return age >= 0 && age < limit;
}
