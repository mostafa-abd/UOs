/** Words for networks, without anything that draws or asks. */

/** Servers that answer encrypted. The addresses are in universal-os-warden, names.rs. */
export const dnsServers = [
  [
    '',
    'The default of each network',
    'Your internet provider or the router can see the names of all pages',
  ],
  ['cloudflare', 'Cloudflare', 'Fast. Blocks nothing'],
  ['cloudflare-family', 'Cloudflare for families', 'Blocks malware and adult content'],
  ['quad9', 'Quad9', 'Blocks pages that are known to be dangerous'],
  ['adguard', 'AdGuard', 'Blocks advertising and trackers'],
  ['mullvad', 'Mullvad', 'Blocks nothing, stores no records'],
  ['google', 'Google', 'Fast. Blocks nothing'],
  ['own', 'Another server…', ''],
];

export const kinds = {
  wifi: 'Wi-Fi',
  cable: 'Network cable',
  mobile: 'Mobile internet',
  bluetooth: 'Bluetooth',
  dsl: 'DSL',
  vpn: 'VPN',
};

/** "12.4", "310", "0.8" megabits, as a person would say it. */
export const speedText = (megabits) =>
  `${megabits >= 100 ? Math.round(megabits) : megabits.toFixed(1)} Mbit/s`;

/** What such a line is good for. The numbers are what the services themselves ask for. */
export function speedWords({ down, up, delay }) {
  const good = [
    [down >= 25, 'films in 4K'],
    [down >= 5 && down < 25, 'films in full HD'],
    [down >= 1 && down < 5, 'films in low resolution'],
    [down >= 3 && up >= 3 && delay < 150, 'video calls'],
    [delay < 60 && down >= 3, 'games with others'],
  ].filter(([fits]) => fits);
  if (!good.length) return 'Enough for messages and simple pages.';
  const names = good.map(([, name]) => name);
  const last = names.pop();
  return `Enough for ${names.length ? `${names.join(', ')} and ${last}` : last}.`;
}

/** Wi-Fi bands have names that people know from their router. */
export const bandOf = (frequency) => {
  const mhz = Number(frequency);
  if (!mhz) return '';
  return mhz < 3000 ? '2.4 GHz' : mhz < 5925 ? '5 GHz' : '6 GHz';
};

export const safetyOf = (security) =>
  !security || security === '--'
    ? 'None. Others nearby can read the traffic'
    : /WEP/.test(security)
      ? 'WEP, which is easy to break'
      : security;

/** Which programs stand for a door that waits for others, in words. */
export const doorName = ({ program, app, port }) =>
  app?.split('.').at(-1) || program || `Port ${port}`;

/** Doors that people open often: name, number, kind. */
export const knownDoors = [
  ['Minecraft', 25565, 'tcp'],
  ['Minecraft Bedrock', 19132, 'udp'],
  ['Web page', 80, 'tcp'],
  ['Web page during creation', 3000, 'tcp'],
  ['Syncthing', 22000, 'tcp'],
  ['Jellyfin', 8096, 'tcp'],
  ['Steam Remote Play', 27036, 'tcp'],
];

/** "2 minutes ago", "3 days ago" for a moment in seconds. */
export function lastUsed(seconds, now = Date.now() / 1000) {
  if (!seconds) return 'Never used';
  const days = Math.floor((now - seconds) / 86400);
  if (days < 1) return 'Used today';
  if (days < 2) return 'Used yesterday';
  return days < 60 ? `Used ${days} days ago` : `Used ${Math.round(days / 30)} months ago`;
}
