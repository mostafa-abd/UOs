/** The list of all saved passwords, as the page shows it: what each one is for, and how to find it. */

/** "https://www.example.com/login" becomes "example.com". */
export function siteName(address) {
  try {
    const { protocol, hostname } = new URL(address);
    if (['http:', 'https:'].includes(protocol)) return hostname.replace(/^www\./, '');
  } catch {
    // Shown as it is.
  }
  return address;
}

const kinds = {
  mail: ['', 'Internet Accounts'],
  server: ['', 'A server in Files'],
  backup: ['Backup', 'The password that opens your backup'],
  screen: ['Sharing this screen', 'The password that you gave to others'],
};

/** The parts of the page, each with { kind, id, name, detail }. Parts without anything are left out. */
export function partsOf({ networks = [], web = [], own = [], apps = [] }, search = '') {
  const byName = (a, b) => a.name.localeCompare(b.name) || a.detail.localeCompare(b.detail);
  const parts = [
    [
      'Web pages',
      web.map(({ id, site, user }) => ({ kind: 'web', id, name: siteName(site), detail: user })),
    ],
    ['Wi-Fi', networks.map(({ id, name }) => ({ kind: 'network', id, name, detail: '' }))],
    [
      'Apps of Universal OS',
      own.map(({ kind, id, name }) => ({
        kind,
        id: String(id),
        name: name || kinds[kind][0],
        detail: kinds[kind][1],
      })),
    ],
    [
      'Other apps',
      apps.map(({ id, name }) => ({ kind: 'app', id, name: name || 'Without a name', detail: '' })),
    ],
  ];
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = ({ name, detail }) =>
    words.every((word) => `${name} ${detail}`.toLowerCase().includes(word));
  return parts
    .map(([title, list]) => ({ title, list: list.filter(fits).sort(byName) }))
    .filter(({ list }) => list.length);
}

export const samples = {
  networks: [
    { id: 'n1', name: 'Home' },
    { id: 'n2', name: 'Café Central' },
  ],
  web: [
    { id: 'w1', site: 'https://www.example.com/login', user: 'mona@example.com' },
    { id: 'w2', site: 'https://shop.example.org/', user: 'mona' },
  ],
  own: [{ kind: 'mail', id: 'mona@example.com', name: 'mona@example.com' }],
  apps: [],
  offers: true,
  closed: null,
};
