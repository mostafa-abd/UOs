/**
 * What can be wrong with the sound, in the order in which it is asked, and what repairs it. Works
 * with the answer of "sound-check.look", see system/src/sound_check.rs.
 */

/** "Headphones · Built-in Audio" */
export const deviceName = ({ name, plug }) =>
  [plug, name].filter(Boolean).join(' · ') || 'Unknown device';
/** The numbers of devices change, their names stay. */
export const sameDevice = (a, b) => (a.node ? a.node === b.node : !b.node && a.name === b.name);
export const usedOf = (devices) => devices.find(({ used }) => used) ?? null;

/** What is better than nothing, and what people can hear well. */
export const GOOD_VOLUME = 60;
const LOW_VOLUME = 30;
const LOW_INPUT = 20;

const AGAIN = {
  id: 'again',
  text: 'The sound system of this computer does not respond.',
  fix: 'Start Again',
};

function levelProblems({ volume, muted }, lowest, words) {
  if (muted || volume === 0) return [{ id: 'muted', text: words.off, fix: 'Turn It On' }];
  if (volume < lowest) return [{ id: 'low', text: words.low(volume), fix: 'Make It Louder' }];
  return [];
}

function outputProblems(isPoor, { outputs, output, elsewhere, headsets }, apps) {
  if (!outputs.length)
    return [
      {
        id: 'no-output',
        text: 'This computer finds no speakers and no headphones.',
        detail: 'Connect them, or check whether a driver is missing.',
        place: ['drivers', 'Drivers…'],
      },
    ];
  const used = usedOf(outputs);
  const list = [];
  if (used?.empty && outputs.length > 1)
    list.push({
      id: 'empty',
      text: `Nothing is connected to “${deviceName(used)}”, and the sound is sent there.`,
      fix: 'Use Another One',
    });
  if (output)
    list.push(
      ...levelProblems(output, LOW_VOLUME, {
        off: 'The sound is turned off.',
        low: (volume) => `The volume is set to only ${volume}%.`,
      }),
    );
  for (const { id, app, device, serial } of elsewhere)
    list.push({
      ...{ id: `elsewhere ${id}`, stream: id, serial },
      text: `${app} plays to “${device ?? 'Unknown device'}” and not to the device that you have chosen.`,
      fix: 'Use Here',
      done: `${app} now plays to the chosen device.`,
    });
  for (const { name, streams, volume } of apps)
    if (volume < (isPoor ? LOW_VOLUME : 1))
      list.push({
        ...{ id: `app ${name}`, streams, volume },
        text: volume ? `${name} is set to only ${volume}%.` : `${name} is turned off.`,
        fix: volume ? 'Make It Louder' : 'Turn It On',
        done: `The volume of ${name} was increased.`,
      });
  for (const { card, name, now, music, talks } of headsets)
    if (isPoor && talks && music !== null)
      list.push({
        ...{ id: `headset ${card}`, card, now, next: music },
        text: `“${name}” is in the mode for phone calls, in which music sounds thin.`,
        detail: 'Its microphone is off in the mode for music.',
        fix: 'Use the Mode for Music',
        done: `“${name}” is now in the mode for music.`,
      });
  return list;
}

function inputProblems({ inputs, input, headsets }) {
  const quiet = headsets.find(({ talk, talks }) => talk !== null && !talks);
  if (!inputs.length)
    return [
      quiet
        ? {
            ...{ id: `headset ${quiet.card}`, card: quiet.card, now: quiet.now, next: quiet.talk },
            text: `“${quiet.name}” is in the mode for music, in which its microphone is off.`,
            detail: 'Music sounds thin in the mode for calls.',
            fix: 'Use the Mode for Calls',
            done: `“${quiet.name}” is now in the mode for calls.`,
          }
        : {
            id: 'no-input',
            text: 'This computer finds no microphone.',
            detail: 'Connect one, or check whether a driver is missing.',
            place: ['drivers', 'Drivers…'],
          },
    ];
  const used = usedOf(inputs);
  return [
    ...(used?.empty && inputs.length > 1
      ? [
          {
            id: 'empty',
            text: `Nothing is connected to “${deviceName(used)}”, and it is the chosen microphone.`,
            fix: 'Use Another One',
          },
        ]
      : []),
    ...(input
      ? levelProblems(input, LOW_INPUT, {
          off: 'The microphone is turned off for all apps.',
          low: (volume) => `The microphone is set to only ${volume}%.`,
        })
      : []),
  ];
}

/**
 * Everything that is wrong for "silent", "poor" or "voice". `apps` are the sliders of the apps that
 * play, as { name, streams, volume }.
 */
export function problemsOf(kind, facts, apps = []) {
  if (!facts.answers) return [AGAIN];
  return kind === 'voice' ? inputProblems(facts) : outputProblems(kind === 'poor', facts, apps);
}

/** The next device to try, one with something in its plug first. */
export function nextDevice(devices, tried) {
  const left = devices.filter(
    (device) => !device.used && !tried.some((one) => sameDevice(one, device)),
  );
  return left.find(({ empty }) => !empty) ?? left[0] ?? null;
}

/** What the test of a microphone says about the loudest moment, 0 to 1. */
export function voiceWords(loudest) {
  if (loudest < 0.005) return 'silent';
  return loudest < 0.06 ? 'quiet' : 'good';
}

/** How far the bar goes, 0 to 100. People hear in steps that double. */
export const levelOf = (loudest) =>
  Math.round(Math.max(0, Math.min(1, 1 + Math.log10(Math.max(loudest, 1e-6)) / 2.5)) * 100);

/** Which right keeps an app from the microphone, or null. The answer of "rights.of" is asked. */
export function keptFrom(kind, rights) {
  if (kind === 'web') return rights.microphone === 'no' ? ['microphone', 'yes', 'no'] : null;
  return rights.sound === false ? ['sound', true, false] : null;
}

/** For the preview, which has no sound card to ask. */
export const samples = () => ({
  answers: true,
  outputs: [
    { key: 'node 50', name: 'Built-in Audio', plug: 'Speakers', used: true, node: 'speakers' },
    { key: 'node 51', name: 'Television', plug: null, used: false, node: 'hdmi' },
  ],
  inputs: [{ key: 'node 60', name: 'Built-in Audio', plug: 'Microphone', used: true, node: 'mic' }],
  output: { volume: 40, muted: true },
  input: { volume: 12, muted: false },
  ...{ elsewhere: [], headsets: [], cards: [] },
});
