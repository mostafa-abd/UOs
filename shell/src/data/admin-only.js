/**
 * What in System Settings changes the computer for everybody. Only an account that manages the
 * computer may do it: the helpers with more rights refuse all others (FOR_ADMINS in the keeper, all
 * but FOR_ALL in the warden, and polkit for the clock). The page says so before somebody tries.
 */

/** Buttons and switches, by their action. A list names the only values that everybody may use. */
const actions = new Map(
  [
    ...['part:add', 'part:remove', 'part:turn'],
    ...['door:open', 'door:let', 'door:close'],
    'net:name',
    ...['printers:add', 'printers:by-address', 'printers:remove', 'printers:remove-all'],
    ...['share:add', 'share:remove', 'share:secret', 'share:printers'],
    ...['remote:switch', 'remote:ask'],
    ...['startup:wake', 'startup:wake-day'],
    ...['updates:automatic', 'updates:metered', 'updates:back'],
    ...['drivers:fix-all', 'drivers:code', 'drivers:automatic', 'drivers:look'],
    ...['drivers:firmware', 'disk:check', 'disk:check-stop'],
    ...['time:automatic', 'time:find', 'backup:past', 'backup:forget'],
  ].map((action) => [action, []]),
);
// The radios and the sound belong to who sits here.
actions.set('drivers:fix', ['wifi-on', 'bluetooth-on', 'sound-on', 'sound-again']);

/** Menus and fields that save by themselves. */
export const adminFields = [
  ...['firewall', 'dns', 'share', 'remote-control', 'charge-limit', 'updates-pause'].map(
    (name) => `[data-${name}]`,
  ),
  ...['#wake-time', '#time-zone', '[data-form="time-set"] input', '[data-form="time-set"] button'],
].join(', ');

export const isForAdmins = (action, value = '') =>
  actions.has(action) && !actions.get(action).includes(value);

/** The line above a page. `some` is whether there is something left that everybody may change. */
export const adminLine = (some) =>
  some
    ? 'What is gray here can only be changed by somebody who manages this computer.'
    : 'Only somebody who manages this computer can change this.';
