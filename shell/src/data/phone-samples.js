/**
 * The devices that the browser and the test app show. They answer the same questions as the
 * program behind the shell, so Phone itself does not know the difference. Nothing leaves the page.
 */
const MINUTE = 60_000;
const ago = (minutes) => Date.now() - minutes * MINUTE;

const people = [
  { name: 'Ada Brook', numbers: ['+49 30 1234501'] },
  { name: 'Ben Castle', numbers: ['+49 30 1234502', '+49 171 5550102'] },
  { name: 'Mia Fields', numbers: ['+49 30 1234503'] },
  { name: 'Noah Lake', numbers: ['+49 30 1234504'] },
  { name: 'Repair Shop', numbers: ['+49 30 1234505'] },
];

const message = (id, minutes, text, out = false) => ({
  id: String(id),
  people: [],
  text,
  date: ago(minutes),
  out,
  failed: false,
  read: true,
  files: [],
  from: '',
});

const threads = {
  1: {
    people: [people[0]],
    messages: [
      message(1, 1530, 'Are you coming on Sunday?'),
      message(2, 1524, 'Yes! I bring the cake.', true),
      { ...message(3, 14, 'Great. The train is at ten, I wait at the front door.'), read: false },
    ],
  },
  2: {
    people: [people[4]],
    messages: [message(4, 3000, 'Your bike is ready. We are open until six.')],
  },
  3: {
    people: [people[1], people[2]],
    messages: [
      message(5, 5900, 'Who has the tickets?'),
      message(6, 5880, 'I do. See you there.', true),
    ],
  },
};

const phone = {
  id: 'sample-phone',
  name: 'My Phone',
  kind: 'phone',
  linked: true,
  near: true,
  bluetooth: false,
  off: [],
  battery: null,
  can: ['files', 'clipboard', 'notifications', 'messages', 'calls', 'media', 'browse', 'find'],
  talk: {
    battery: { charge: 82, charging: true },
    notices: 2,
    unread: 1,
    call: null,
    media: { player: 'Music', title: 'Morning Walk', artist: 'The Samples', playing: true },
    people: people.length,
    trouble: null,
  },
};
const laptop = {
  id: 'sample-laptop',
  name: 'Old Laptop',
  kind: 'laptop',
  linked: true,
  near: false,
  bluetooth: false,
  off: [],
  battery: null,
  can: null,
  talk: {},
};
const tablet = {
  id: 'sample-tablet',
  name: 'Kitchen Tablet',
  kind: 'tablet',
  linked: false,
  near: true,
  link: null,
};

let notices = [
  {
    id: 'a',
    app: 'Calendar',
    title: 'Dentist',
    text: 'Tomorrow at 9:00',
    time: ago(35),
    actions: [],
    reply: null,
    clear: true,
  },
  {
    id: 'b',
    app: 'Chat',
    title: 'Noah Lake',
    text: 'Did you see the pictures?',
    time: ago(3),
    actions: ['Mark as read'],
    reply: 'r',
    clear: true,
  },
];

const state = {
  name: 'My Computer',
  devices: [{ ...phone, bluetooth: false }, laptop, tablet],
  networks: [{ id: 'home', name: 'Home', kind: 'wifi', address: '192.168.1.20', trusted: true }],
  known: [{ id: 'home', name: 'Home' }],
  nearby: false,
  around: [
    { id: 'n1', name: 'Quick Otter', kind: 'mobile', model: 'Phone', secure: true },
    { id: 'n2', name: 'Studio', kind: 'desktop', model: 'Computer', secure: true },
  ],
  asks: [],
  moves: [
    {
      id: 1,
      device: 'My Phone',
      name: 'Beach.jpg',
      out: false,
      size: 3_400_000,
      done: 3_400_000,
      state: 'done',
      note: null,
    },
  ],
  radio: { there: true, on: true, looks: false, found: [] },
  hands: { phones: ['sample-phone'], calls: [] },
};
const hotspot = { there: true, can: true, on: false };

let tell = () => {};
export const onSamples = (listener) => (tell = listener);
const changed = () => (tell({ state: structuredClone(state) }), null);
const find = (id) => state.devices.find((device) => device.id === id);

const answers = {
  state: () => state,
  look: () => state,
  name: ({ name }) => ((state.name = name), changed()),
  trust: ({ network, on }) => (
    (state.networks.find(({ id }) => id === network).trusted = on),
    changed()
  ),
  link({ device }) {
    const one = find(device);
    one.link = { code: '4F2A 91C7', ours: true };
    setTimeout(() => {
      Object.assign(one, { linked: true, link: null, off: [], can: ['files', 'find'], talk: {} });
      tell({ linked: { device, name: one.name } });
      changed();
    }, 2500);
    return (changed(), { code: one.link.code });
  },
  unlink: ({ device }) => (
    (state.devices = state.devices.filter(({ id }) => id !== device)),
    changed()
  ),
  allow({ device, ability, on }) {
    const one = find(device);
    one.off = on ? one.off.filter((id) => id !== ability) : [...one.off, ability];
    return changed();
  },
  nearby: ({ on }) => ((state.nearby = on), changed()),
  threads: () =>
    Object.entries(threads)
      .map(([id, { people, messages }]) => {
        const { text, date, out, read, files } = messages.at(-1);
        const names = people.map(({ name, numbers }) => ({ name, number: numbers[0] }));
        return { id, people: names, text, date, out, read, files: files.length };
      })
      .sort((a, b) => b.date - a.date),
  thread: ({ thread }) => ({
    messages: threads[thread].messages.map((one) => ({
      ...one,
      from: threads[thread].people[0].name,
    })),
    near: true,
  }),
  text({ to, text }) {
    const known = Object.values(threads).find(({ people }) =>
      people.every(({ numbers }) => to.includes(numbers[0])),
    );
    known?.messages.push(message(Date.now(), 0, text, true));
    return null;
  },
  find: ({ text }) =>
    Object.entries(threads).flatMap(([thread, { messages }]) => {
      const hit = messages.findLast((one) => one.text.toLowerCase().includes(text.toLowerCase()));
      return hit ? [{ thread, text: hit.text, date: hit.date, out: hit.out }] : [];
    }),
  see({ thread }) {
    threads[thread].messages.at(-1).read = true;
    phone.talk.unread = 0;
    return changed();
  },
  people: () => people,
  calls: () => [
    { name: 'Ada Brook', number: '+49 30 1234501', date: ago(50), way: 'in' },
    { name: 'Mia Fields', number: '+49 30 1234503', date: ago(1600), way: 'missed' },
    { name: 'Repair Shop', number: '+49 30 1234505', date: ago(3100), way: 'out' },
  ],
  notices: () => [...notices].reverse(),
  dismiss: ({ notice }) => (
    (notices = notices.filter(({ id }) => id !== notice)),
    (phone.talk.notices = notices.length),
    changed()
  ),
  reply: ({ notice }) => answers.dismiss({ notice }),
  press: ({ notice }) => answers.dismiss({ notice }),
  dial({ number }) {
    const known = people.find(({ numbers }) => numbers.includes(number));
    const call = { id: 'c', device: phone.id, name: known?.name ?? '', number, state: 'dialing' };
    state.hands.calls = [call];
    setTimeout(() => {
      if (state.hands.calls[0] !== call) return;
      Object.assign(call, { state: 'active', seconds: 0 });
      changed();
    }, 2000);
    return changed();
  },
  tone: () => null,
  call({ what }) {
    if (what === 'end') state.hands.calls = [];
    else Object.assign(state.hands.calls[0], { state: 'active', seconds: 0 });
    return changed();
  },
  hotspot({ on }) {
    if (on != null) hotspot.on = on;
    return hotspot.on ? { ...hotspot, name: 'My Computer', password: 'sample-password' } : hotspot;
  },
  bluetooth({ on }) {
    state.radio = { ...state.radio, looks: on, found: [] };
    return changed();
  },
  clear: () => ((state.moves = []), changed()),
  media({ action }) {
    const { media } = find(phone.id).talk;
    if (action === 'PlayPause') media.playing = !media.playing;
    return changed();
  },
};

/** What a sample cannot do says so, instead of pretending that a device got something. */
export async function askSamples(name, about) {
  if (!answers[name]) throw new Error('This only works on Universal OS itself.');
  return structuredClone(answers[name](about));
}
