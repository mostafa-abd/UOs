/**
 * Servers that Files can connect: shared folders of other computers and disks on the internet.
 * A connected one is a disk like the others, see disks.js. What the computer does is in
 * system/src/servers/. In a browser there is one sample, which cannot be connected.
 */
import { call, onSystem, system } from '../core/system.js';

const samples = [
  {
    id: 2000001,
    name: 'films on nas',
    server: 'smb',
    state: 'closed',
    address: 'smb://nas/films',
    user: 'mona',
    note: null,
    auto: false,
    asks: true,
  },
];
let known = { servers: system ? [] : samples, hasTool: false, download: 16, installed: 59 };
/** What was found in the network, or null before somebody looked. */
let around = null;
let isLooking = false;
let onChange = () => {};

export const listServers = () => known.servers;
export const findServer = (id) => known.servers.find((one) => String(one.id) === String(id));
export const serversAround = () => around;
export const looksAround = () => isLooking;
/** How many MB the program has that some servers need, or 0 when it is here. */
export const missingTool = () => (known.hasTool ? 0 : known.download);
/** Whether an address needs that program. One of Windows does only when it names no folder. */
export function needsTool(text) {
  const kind = kindOfAddress(text);
  if (kind === 'smb') return !/^[^/\\]*[/\\]{2}[^/\\]+[/\\]+[^/\\]/.test(text.trim());
  return Boolean(kind) && kind !== 'sftp';
}

/** The kinds, and what their addresses begin with. */
export const serverKinds = {
  smb: ['Windows or Mac', 'smb://'],
  sftp: ['SFTP', 'sftp://'],
  webdav: ['WebDAV', 'https://'],
  ftp: ['FTP', 'ftp://'],
};
export const cloudKinds = { drive: 'Google Drive', onedrive: 'OneDrive', dropbox: 'Dropbox' };

/** The kind of an address that is typed, or null while it is not clear. */
export function kindOfAddress(text) {
  const typed = text.trim().toLowerCase();
  if (typed.startsWith('\\\\')) return 'smb';
  const scheme = /^([a-z]+):\/\//.exec(typed)?.[1];
  if (['smb', 'cifs'].includes(scheme)) return 'smb';
  if (['sftp', 'ssh'].includes(scheme)) return 'sftp';
  if (['http', 'https', 'dav', 'davs', 'webdav', 'webdavs'].includes(scheme)) return 'webdav';
  return ['ftp', 'ftps'].includes(scheme) ? 'ftp' : null;
}
/** Whether others on the way could read what goes to this address. */
export const isOpenWay = (text) => /^\s*(http|dav|webdav|ftp):\/\//i.test(text);

const NOT_HERE = 'Servers can be connected on the computer itself, and not in this preview.';
const ask = (...args) => (system ? call(...args) : Promise.reject(new Error(NOT_HERE)));

export async function loadServers() {
  if (!system) return;
  try {
    known = await call('servers.list');
    onChange();
  } catch {
    // An older system does not know servers, and then the list stays empty.
  }
}

/** Looks for computers that share something. It takes some seconds and happens only when asked. */
export async function lookAround() {
  if (isLooking) return;
  isLooking = true;
  onChange();
  around = system ? await call('servers.look').catch(() => []) : [];
  isLooking = false;
  onChange();
}

/** Hears how far a download is, in percent, or the page for signing in. */
let hear = () => {};

/**
 * Connects, and fetches the program for it first when it is missing. The answer is { id }, or
 * { folders } when somebody has to choose one of them.
 */
async function withTool(work, listener) {
  hear = listener;
  let answer = await work();
  if (answer?.needs === 'tool') {
    await ask('servers.get');
    await loadServers();
    answer = await work();
  }
  await loadServers();
  return answer;
}
export const connectServer = (wish, listener) =>
  withTool(() => ask('servers.connect', wish), listener);
export const signInTo = (kind, listener) => withTool(() => ask('servers.signIn', kind), listener);
export const stopConnecting = () => system && call('servers.stop').catch(() => {});

export async function changeServer(id, wish) {
  await ask('servers.change', Number(id), wish);
  await loadServers();
}
export async function forgetServer(id) {
  await ask('servers.forget', Number(id));
  await loadServers();
}

export function initServerData(changed) {
  onChange = changed;
  onSystem('servers', (news) => hear(news));
  onSystem('disks', loadServers);
  loadServers();
}
