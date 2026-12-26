/** What "Bring Your Things" shows: programs and folders from Windows, each with its true state. */

const words = {
  waiting: 'Waiting',
  working: 'Working…',
  ready: 'Ready',
  ask: 'Action required',
  no: 'Not possible',
};

export const wordOf = (state) => words[state] ?? words.waiting;

/** Each program of the package with its state. What was never begun waits. */
export function thingsOf({ package: found, state }) {
  return (found?.programs ?? []).map((program) => {
    const item = state?.items?.[program.id] ?? {};
    return {
      ...program,
      state: words[item.state] ? item.state : 'waiting',
      reason: item.why ?? '',
      look: item.look === true,
    };
  });
}

/** Everything that was kept: what comes out of the package, and what is still on the old drive. */
export function foldersOf({ package: found, state }) {
  const done = new Map((state?.kept?.paths ?? []).map((path) => [path.from.toLowerCase(), path]));
  return (found?.files ?? [])
    .filter(({ to }) => to)
    .map((folder) => {
      const moved = done.get(folder.from.toLowerCase());
      return {
        ...folder,
        state: moved?.moved ? 'ready' : 'waiting',
        bytes: moved?.moved ? moved.bytes : folder.bytes,
        count: moved?.moved ? moved.files : folder.count,
      };
    });
}

/** What is still on the old drive and stops the last step: nobody decided, or it cannot be read. */
export const leftOf = ({ state }) => state?.kept?.left ?? [];

/** One line for the top. It never says more than what is known. */
export function summary(things, folders, left) {
  const all = [...things, ...folders];
  if (!all.length) return 'There is nothing to transfer';
  const count = (state) => all.filter((one) => one.state === state).length;
  const ready = count('ready');
  if (ready === all.length && !left.length) return 'Everything is in place';
  const parts = [`${ready} of ${all.length} ready`];
  if (count('ask'))
    parts.push(`${count('ask')} require${count('ask') === 1 ? 's' : ''} your action`);
  if (count('no')) parts.push(`${count('no')} not possible`);
  if (left.length)
    parts.push(`${left.length} item${left.length === 1 ? '' : 's'} still on the Windows drive`);
  return parts.join(', ');
}

/** Whether there is work that a click on Start would do. */
export const hasWork = (things, folders) =>
  [...things, ...folders].some(({ state }) => state === 'waiting' || state === 'working');

/** The browsers that sign-ins and bookmarks can be put into. */
export const targets = (browsers) =>
  browsers.filter(({ installed, speaks }) => installed && speaks).map(({ id, name }) => [id, name]);

/** The browsers that bookmarks and history can be read from directly. */
export const sources = (browsers) =>
  browsers
    .filter(({ id, installed, speaks }) => installed && (speaks || id === 'firefox'))
    .map(({ id, name }) => [id, name]);

/** Sentences about what came out of a file with sign-ins, or out of another browser. */
export function resultOf({ bookmarks, history, sites, ended }) {
  const lines = [];
  if (bookmarks)
    lines.push(
      `Bookmarks added: ${bookmarks.added}${bookmarks.there ? `. Already present: ${bookmarks.there}` : ''}${bookmarks.refused ? `. Not accepted by the browser: ${bookmarks.refused}` : ''}.`,
    );
  if (history)
    lines.push(
      `Pages added to the history: ${history.added}. They are listed with the current time.`,
    );
  if (sites) {
    const good = sites.filter(({ wanted, kept }) => kept === wanted).length;
    lines.push(`Sites with all sign-ins accepted by the browser: ${good} of ${sites.length}.`);
  }
  if (ended) lines.push(`Expired sign-ins that were left out: ${ended}.`);
  return lines.length ? lines : ['There was nothing to add.'];
}

/** The sites of a file, those with the most in them first, as they are likely to be the important ones. */
export const sitesOf = (sites = []) =>
  [...sites]
    .sort((one, other) => other.wanted - one.wanted || one.site.localeCompare(other.site))
    .map(({ site, wanted, kept }) => ({ site, isWhole: wanted === kept }));

/** How each browser gives its passwords away. The words are those of its own menus. */
const passwordWays = {
  chromium: [
    'Menu › Passwords and autofill › Password Manager › Settings › Download file',
    'Menu › Passwords and autofill › Password Manager › Settings › Import passwords',
  ],
  edge: [
    'Menu › Settings › Passwords › More actions › Export passwords',
    'Menu › Settings › Passwords › More actions › Import passwords',
  ],
  firefox: ['Menu › Passwords › ⋯ › Export passwords', 'Menu › Passwords › ⋯ › Import from a file'],
};

export const passwordWay = (id) => passwordWays[id] ?? passwordWays.chromium;

/** For a browser and for the tests: a made-up computer. */
export const sampleThings = {
  package: {
    made: '2026-01-01T10:00:00Z',
    mark: 'sample',
    trial: true,
    from: { drive: 'C', serial: '00000000' },
    programs: [
      { id: 'edge', name: 'Microsoft Edge', data: true, signin: true, bytes: 48_000_000 },
      { id: 'vlc', name: 'VLC', data: true, signin: false, bytes: 90_000 },
      { id: 'telegram', name: 'Telegram Desktop', data: true, signin: false, bytes: 61_000_000 },
      { id: 'notepadpp', name: 'Notepad++', data: true, signin: false, bytes: 14_000_000 },
      { id: 'photoshop', name: 'Photoshop', data: false, signin: false, bytes: 0 },
    ],
    files: [
      {
        from: 'C:\\Users\\Demo\\Downloads',
        to: '~/Downloads',
        bytes: 3_200_000_000,
        count: 214,
        place: 'stays',
      },
    ],
  },
  state: {
    busy: false,
    items: {
      edge: {
        state: 'ask',
        why: 'Please open its sign-ins with the password that you chose in Windows',
        look: false,
      },
      vlc: { state: 'ready', why: '', look: false },
      telegram: {
        state: 'ask',
        why: 'Please open it and check that everything is there',
        look: true,
      },
      photoshop: {
        state: 'no',
        why: 'It is only available for Windows. GIMP serves the same purpose and is available in the Store',
        look: false,
      },
    },
    sites: {},
    kept: {
      paths: [],
      left: [{ from: 'C:\\Holiday.mp4', why: 'No decision has been made about this item yet' }],
      complete: false,
    },
  },
  stays: false,
  problem: null,
};

export const sampleBrowsers = [
  { id: 'brave', name: 'Brave', installed: true, open: false, speaks: true },
  { id: 'edge', name: 'Microsoft Edge', installed: true, open: false, speaks: false },
  { id: 'firefox', name: 'Firefox', installed: true, open: false, speaks: false },
];
