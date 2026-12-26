/** Reading text aloud: with eSpeak NG on the system, with the voice of the browser elsewhere. */
import { registerActions } from '../core/actions.js';
import { prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { voiceFor } from '../data/access.js';
import { notify } from './notifications.js';

/** Whether the voices are there. Null before it is known. */
let ready = system ? null : Boolean(globalThis.speechSynthesis);
let getting = null;
const listeners = [];
export const speechIsReady = () => ready;
export const speechIsComing = () => Boolean(getting);
export const onSpeech = (listener) => listeners.push(listener);
const tell = () => listeners.forEach((listener) => listener());

export async function askSpeech() {
  if (!system || ready) return ready;
  ready = await call('speech.state').then(
    ({ there }) => there,
    () => false,
  );
  tell();
  return ready;
}

/** Downloads the voices, once. */
export function getSpeech() {
  getting ??= call('speech.get')
    .then(() => {
      ready = true;
      return true;
    })
    .catch(({ message }) => {
      notify('settings', 'The voices were not downloaded', message);
      return false;
    })
    .finally(() => {
      getting = null;
      tell();
    });
  tell();
  return getting;
}

export function stopSpeaking() {
  if (system) call('speech.stop').catch(() => {});
  else globalThis.speechSynthesis?.cancel();
}

/** Reads a text. What was read before stops. */
export function speak(text) {
  if (!text?.trim()) return;
  const voice = voiceFor(text, prefs);
  if (system)
    return call('speech.say', text, voice, prefs.speechRate, prefs.speechPitch).catch(() => {});
  const words = new SpeechSynthesisUtterance(text);
  words.lang = voice.split('+')[0];
  words.rate = prefs.speechRate / 175;
  globalThis.speechSynthesis?.cancel();
  globalThis.speechSynthesis?.speak(words);
}

/** The first time, the voices have to come first. */
export async function prepareSpeech() {
  if (await askSpeech()) return true;
  notify('settings', 'Voices are being downloaded', '12 MB from Debian. This happens once.');
  return getSpeech();
}

/** Reads what is marked in any app. The same key stops it. */
async function readChosen() {
  if (system && (await call('speech.state').catch(() => null))?.speaking) return stopSpeaking();
  if (!system && globalThis.speechSynthesis?.speaking) return stopSpeaking();
  const text = system
    ? await call('speech.chosen').catch(() => '')
    : String(globalThis.getSelection?.() ?? '');
  if (!text.trim())
    return notify('settings', 'Nothing to read', 'First select some text, then press the keys.');
  if (await prepareSpeech()) speak(text);
}

export const initSpeech = () =>
  registerActions({
    'speech:read': readChosen,
    'speech:stop': stopSpeaking,
    'speech:get': getSpeech,
    'speech:try': async () => {
      if (await prepareSpeech()) speak('Hello. This is how I read to you.');
    },
  });
