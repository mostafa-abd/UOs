/**
 * Airplane mode, without anything that draws or asks. A flight is { before, kept }: the radios that
 * were on before, and those that the user turned on again on the way, such as Wi-Fi in the plane.
 */
export const RADIOS = ['wifi', 'bluetooth', 'mobile'];

/** The radios that are on. */
export const radiosOn = ({ network, bluetooth } = {}) =>
  RADIOS.filter(
    (name) => ({ wifi: network?.wifi, bluetooth: bluetooth?.on, mobile: network?.mobile })[name],
  );

export const hasRadios = ({ network, bluetooth } = {}) =>
  Boolean(network?.adapter || bluetooth?.adapter || network?.mobile != null);

const all = (names, isOn) => Object.fromEntries(names.map((name) => [name, isOn]));

/** What to remember, and what to change. */
export const takeOff = (on) => ({ flight: { before: on, kept: [] }, change: all(on, false) });

/** Exactly what was on before comes back. What was turned on during the flight stays on. */
export const land = ({ before }, on) =>
  all(
    before.filter((name) => !on.includes(name)),
    true,
  );

/** The user turned one on or off during the flight. */
export const byHand = ({ before, kept }, name, isOn) => ({
  before,
  kept: isOn ? [...new Set([...kept, name])] : kept.filter((other) => other !== name),
});

/** What came back by itself with a restart. */
export const strays = ({ kept }, on) =>
  all(
    on.filter((name) => !kept.includes(name)),
    false,
  );
