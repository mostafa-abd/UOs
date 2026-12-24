/**
 * Makes system/data/firmware.txt and system/data/devices.txt from Debian's own lists: which package
 * holds a file that a driver asks for, and which package or kernel knows a device. Nothing in them
 * is guessed. Run it on Debian or Ubuntu after a new version of Debian or of the kernel in backports:
 *
 *   node scripts/driver-tables.mjs            needs dpkg-deb, depmod and 700 MB in /var/tmp
 */
import { execFileSync } from 'node:child_process';
import { setDefaultAutoSelectFamilyAttemptTimeout } from 'node:net';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';

const DEBIAN = 'http://deb.debian.org/debian';
const SOURCES = 'https://sources.debian.org/data/non-free-firmware/n/nvidia-graphics-drivers';
const STABLE = 'trixie';
const NEW = 'trixie-backports';

/** Firmware for phones, small boards, network switches and telephone systems is not for a PC. */
const NOT_FOR_PCS =
  /qcom|raspi|prestera|netronome|cavium|dahdi|midisport|atmel|bluez|microcode|gsp|live-task|linux(-nonfree)?$/;
/** Packages whose own data in Debian says which devices they are for. */
const FOR_DEVICES = [
  'broadcom-sta-dkms',
  'firmware-b43-installer',
  'firmware-b43legacy-installer',
  'firmware-ath9k-htc',
  'libfprint-2-2',
];

const path = (name) => fileURLToPath(new URL(`../system/data/${name}`, import.meta.url));

// Servers that are far away do not answer within the quarter of a second that Node gives them.
setDefaultAutoSelectFamilyAttemptTimeout(5000);

async function get(url, tries = 4) {
  try {
    const answer = await fetch(url, { headers: { 'User-Agent': 'curl/8' } });
    if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
    return Buffer.from(await answer.arrayBuffer());
  } catch (error) {
    // A file that is not there does not come with patience.
    if (tries < 2 || / 404$/.test(error.message)) throw error;
    await new Promise((resolve) => setTimeout(resolve, 4000));
    return get(url, tries - 1);
  }
}
const getBytes = async (suite, name) => gunzipSync(await get(`${DEBIAN}/dists/${suite}/${name}`));

/** The packages of one part of Debian: name → { version, size, file }. */
async function packages(suite, area) {
  const folder = `${DEBIAN}/dists/${suite}/${area}/binary-amd64/Packages`;
  const text = await get(`${folder}.gz`).then(
    (bytes) => gunzipSync(bytes).toString(),
    async () =>
      execFileSync('xz', ['--decompress', '--stdout'], {
        input: await get(`${folder}.xz`),
        maxBuffer: 2 ** 30,
      }).toString(),
  );
  const found = new Map();
  for (const part of text.split('\n\n')) {
    const field = (name) => part.match(new RegExp(`^${name}: (.*)$`, 'm'))?.[1];
    // The newest version comes last.
    if (field('Package'))
      found.set(field('Package'), {
        version: field('Version'),
        megabytes: Math.max(1, Math.round(Number(field('Size')) / 1e6)),
        file: field('Filename'),
        depends: field('Depends') ?? '',
      });
  }
  return found;
}

/** Firmware files of one part of Debian: package → names as a driver asks for them. */
async function firmware(suite, area) {
  const found = new Map();
  const folder = 'usr/lib/firmware/';
  const all = await getBytes(suite, `${area}/Contents-all.gz`);
  // The list is sorted by path, and as a whole too long for one text.
  const text = all.subarray(all.indexOf(folder), all.indexOf('\n', all.lastIndexOf(folder)));
  for (const line of text.toString().split('\n')) {
    const [, file, owners] = line.match(/^usr\/lib\/firmware\/(\S+)\s+(\S+)$/) ?? [];
    if (!file) continue;
    for (const owner of owners.split(',')) {
      const name = owner.split('/').pop();
      if (!name.startsWith('firmware-') || NOT_FOR_PCS.test(name)) continue;
      if (!found.has(name)) found.set(name, new Set());
      // Newer packages press their files. The kernel looks for both.
      found.get(name).add(file.replace(/\.(xz|zst)$/, ''));
    }
  }
  return found;
}

/** "amdgpu/" once, and then its files, because most names start like the one before. */
function shorten(files) {
  let folder = '';
  return [...files].sort().map((file) => {
    const end = file.lastIndexOf('/') + 1;
    const line = (file.slice(0, end) === folder ? '' : `${file.slice(0, end)}\n`) + file.slice(end);
    folder = file.slice(0, end);
    return line;
  });
}

async function firmwareTable() {
  const [free, own, next, freeFiles, ownFiles, nextFiles] = await Promise.all([
    packages(STABLE, 'main'),
    packages(STABLE, 'non-free-firmware'),
    packages(NEW, 'non-free-firmware'),
    firmware(STABLE, 'main'),
    firmware(STABLE, 'non-free-firmware'),
    firmware(NEW, 'non-free-firmware'),
  ]);
  const lines = [];
  const add = (mark, name, about, files) => {
    if (files.length) lines.push(`${mark}${name} ${about.megabytes}`, ...shorten(files));
  };
  const known = new Map([...freeFiles, ...ownFiles]);
  for (const [name, files] of [...known].sort())
    add('@', name, free.get(name) ?? own.get(name), [...files]);
  for (const [name, files] of [...nextFiles].sort()) {
    // Only what a newer version of the package adds.
    if (known.has(name))
      add(
        '+',
        name,
        next.get(name),
        [...files].filter((file) => !known.get(name).has(file)),
      );
  }
  return lines;
}

/** What Debian writes about the devices of a package, for its software centers. */
async function deviceNames(area, wanted) {
  const text = (await getBytes(STABLE, `${area}/dep11/Components-amd64.yml.gz`)).toString();
  return text.split('\n---\n').flatMap((part) => {
    const name = part.match(/^Package: (.*)$/m)?.[1];
    const list = part.match(/^\s*modaliases:\n((?:\s*- .*\n?)+)/m)?.[1];
    if (!list || !wanted.includes(name)) return [];
    const names = list.match(/(?:usb|pci):[^'\s]+/g);
    // Vendor and product in capitals, as the kernel writes them.
    return [
      [
        name,
        names.map((id) =>
          id.replace(
            /^usb:v(\w{4})p(\w{4})/i,
            (all) => `usb:v${all.slice(5, 9).toUpperCase()}p${all.slice(10).toUpperCase()}`,
          ),
        ),
      ],
    ];
  });
}

const nvidiaNames = async (version, list) =>
  (await get(`${SOURCES}/${version}/debian/${list}.ids`))
    .toString()
    .match(/^10DE[0-9A-F]{4}/gm)
    .map((id) => `pci:v000010DEd0000${id.slice(4)}*`);

/** Every device that the drivers of a kernel know. */
async function kernelNames(suite, folder) {
  const all = await packages(suite, 'main');
  const release = all.get('linux-image-amd64').depends.match(/linux-image-(\d\S+)/)[1];
  // From 6.19 on, the modules are in a package of their own.
  const pack = all.get(`linux-modules-${release}`) ?? all.get(`linux-image-${release}`);
  const file = `${folder}/${suite}.deb`;
  await writeFile(file, await get(`${DEBIAN}/${pack.file}`));
  execFileSync('dpkg-deb', ['-x', file, `${folder}/${suite}`]);
  // It warns about lists that nothing here needs.
  execFileSync('depmod', ['--basedir', `${folder}/${suite}/usr`, release], { stdio: 'ignore' });
  const text = await readFile(
    `${folder}/${suite}/usr/lib/modules/${release}/modules.alias`,
    'utf8',
  );
  const names = text
    .split('\n')
    .map((line) => line.split(' '))
    .filter(([word]) => word === 'alias');
  return { version: release.split('+')[0], names: names.map(([, name, module]) => [name, module]) };
}

async function newInKernel() {
  const folder = await mkdtemp('/var/tmp/driver-tables-');
  try {
    const old = await kernelNames(STABLE, folder);
    const next = await kernelNames(NEW, folder);
    const known = new Set(old.names.map(([name]) => name));
    const names = next.names
      .map(([name]) => name)
      .filter((name) => /^(pci|usb|hid|sdw|acpi\*):/.test(name) && !known.has(name));
    return { version: next.version, names: [...new Set(names)].sort() };
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

async function devicesTable() {
  const own = await packages(STABLE, 'non-free');
  const { version } = own.get('nvidia-driver');
  const [supported, old390, old470, main, contrib, closed, kernel] = await Promise.all([
    nvidiaNames(version, 'nv-readme'),
    nvidiaNames(version, 'end-of-life-390'),
    nvidiaNames(version, 'end-of-life-470'),
    deviceNames('main', FOR_DEVICES),
    deviceNames('contrib', FOR_DEVICES),
    deviceNames('non-free', FOR_DEVICES),
    newInKernel(),
  ]);
  const lists = [
    ...[...main, ...contrib, ...closed].sort(),
    ['nvidia-driver', supported],
    // The maker has ended these drivers, and Debian 13 has none of them.
    ['nvidia-ended', [...old390, ...old470].sort()],
    [`kernel ${kernel.version}`, kernel.names],
  ];
  return lists.flatMap(([name, names]) => [`@${name}`, ...names]);
}

const HEAD =
  '# Made by scripts/driver-tables.mjs from the lists of Debian. Do not change it by hand.';
const [files, devices] = await Promise.all([firmwareTable(), devicesTable()]);
await mkdir(path(''), { recursive: true });
await writeFile(path('firmware.txt'), [HEAD, ...files, ''].join('\n'));
await writeFile(path('devices.txt'), [HEAD, ...devices, ''].join('\n'));
console.log(`${files.length} lines about firmware, ${devices.length} about devices`);
