import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../migration/${path}`, import.meta.url), 'utf8');
const map = JSON.parse(read('app-map.json'));
const common = read('windows/Common.ps1');
const scanner = read('windows/Get-MigrationPlan.ps1') + common;
const copier = read('windows/Copy-Programs.ps1') + read('windows/Programs.ps1');

const matching = (rules, name) => rules.filter((rule) => new RegExp(rule.match, 'i').test(name));

/** Names as Windows shows them, and the entry that must match. */
const names = {
  'Google Chrome': 'chrome',
  'Mozilla Firefox (x64 en-US)': 'firefox',
  'Mozilla Firefox 115.4.0 ESR (x64 ar)': 'firefox',
  Firefox: 'firefox',
  'Microsoft Edge': 'edge',
  Brave: 'brave',
  'Opera Stable 105.0.4970.21': 'opera',
  'Opera GX Stable 104.0.4944.80': 'opera',
  'VLC media player': 'vlc',
  'LibreOffice 24.8.4.2': 'libreoffice',
  'WPS Office (12.2.0.13431)': 'wps',
  'Microsoft Visual Studio Code (User)': 'vscode',
  'Microsoft Visual Studio Code': 'vscode',
  'PyCharm Community Edition 2024.1': 'jetbrains',
  'IntelliJ IDEA 2024.3.1': 'jetbrains',
  'JetBrains Rider 2024.3': 'jetbrains',
  'Android Studio': 'android-studio',
  'Docker Desktop': 'docker',
  Git: 'git',
  'Git version 2.30.0': 'git',
  'Node.js': 'nodejs',
  'Python 3.12.1 (64-bit)': 'python',
  'Python Launcher': 'python',
  Discord: 'discord',
  'Telegram Desktop': 'telegram',
  Zoom: 'zoom',
  'Zoom(64bit)': 'zoom',
  'Zoom Workplace (64-bit)': 'zoom',
  Slack: 'slack',
  Spotify: 'spotify',
  Steam: 'steam',
  'Minecraft Launcher': 'minecraft',
  'Epic Games Launcher': 'epic',
  'GIMP 2.10.36': 'gimp',
  'Krita (x64) 5.2.2': 'krita',
  Inkscape: 'inkscape',
  Blender: 'blender',
  'Audacity 3.4.2': 'audacity',
  'OBS Studio': 'obs',
  'HandBrake 1.7.2': 'handbrake',
  'DaVinci Resolve': 'davinci',
  'Mozilla Thunderbird (x64 en-US)': 'thunderbird',
  'FileZilla 3.66.4': 'filezilla',
  'FileZilla Client 3.60.1': 'filezilla',
  qBittorrent: 'qbittorrent',
  AnyDesk: 'anydesk',
  TeamViewer: 'teamviewer',
  Dropbox: 'dropbox',
  SumatraPDF: 'sumatrapdf',
  'Notepad++ (64-bit x64)': 'notepadpp',
  'WinRAR 6.24 (64-bit)': 'winrar',
  'IrfanView 4.66 (64-bit)': 'irfanview',
  'foobar2000 v2.1 (x64)': 'foobar2000',
  'Ubisoft Connect': 'ubisoft',
  'Microsoft 365 - en-us': 'office',
  'Microsoft Office Professional Plus 2019 - ar-sa': 'office',
  'Microsoft Office LTSC Standard 2021 - en-us': 'office',
  'Microsoft Teams': 'teams',
  'Microsoft Teams classic': 'teams',
  'Microsoft OneDrive': 'onedrive',
  'Google Drive': 'google-drive',
  WhatsApp: 'whatsapp',
  'WhatsApp Web': 'whatsapp-web',
  Claude: 'claude',
  'Claude Code': 'claude-code',
  ChatGPT: 'chatgpt',
  'Ubuntu 24.04.1 LTS': 'wsl',
  'Antigravity 2.42.0': 'antigravity',
  'Antigravity IDE (User)': 'antigravity-ide',
  'Postman x64 12.31.2': 'postman',
  'GitHub CLI': 'github-cli',
  FFmpeg: 'ffmpeg',
  'UltraISO Premium V9.65': 'ultraiso',
  'Stronghold Crusader Extreme HD': 'stronghold-crusader-extreme',
  'Stronghold Crusader: D.E.': 'stronghold-crusader-de',
  'Stronghold Crusader: Definitive Edition': 'stronghold-crusader-de',
  'PikPak 2.13.1': 'pikpak',
  'X-Mouse Button Control 2.20.5': 'x-mouse',
  'Twinkle Tray 1.17.2': 'twinkle-tray',
  'NetMod version 6.3.0': 'netmod',
  'mpv.net version 7.1.2.0': 'mpv-net',
  QQPlayer: 'qqplayer',
  'CPUID CPU-Z 2.05': 'cpu-z',
  Messenger: 'messenger',
  Figma: 'figma',
  'Canva 1.80.0': 'canva',
  CapCut: 'capcut',
  'Autodesk AutoCAD 2024 - English': 'autocad',
  'AutoCAD 2022': 'autocad',
  iTunes: 'apple-music',
  'Apple Music': 'apple-music',
  'Adobe Photoshop 2024': 'photoshop',
  'Adobe Photoshop CC 2019': 'photoshop',
  'Adobe Photoshop Lightroom 6.14': 'lightroom',
  'Adobe Lightroom Classic': 'lightroom',
  'Adobe Illustrator 2024': 'illustrator',
  'Adobe Premiere Pro 2024': 'premiere',
  'Adobe Acrobat (64-bit)': 'acrobat',
  'Adobe Acrobat Reader DC': 'acrobat',
  'Adobe Reader XI (11.0.23)': 'acrobat',
  'Paint.NET': 'paintdotnet',
  'paint.net': 'paintdotnet',
  'Visual Studio Community 2022': 'visual-studio',
  'Visual Studio Build Tools 2022': 'visual-studio',
  'Microsoft Visual Studio Installer': 'visual-studio',
  ShareX: 'sharex',
  'Internet Download Manager': 'idm',
  '7-Zip 23.01 (x64)': '7zip',
  'PotPlayer-64 bit': 'media-players',
  KMPlayer: 'media-players',
  'K-Lite Codec Pack 17.9.0 Standard': 'media-players',
  'K-Lite Mega Codec Pack 18.0.0': 'media-players',
  'Adobe After Effects 2024': 'after-effects',
  'SOLIDWORKS 2024 SP01': 'solidworks',
  VALORANT: 'riot',
  'League of Legends': 'riot',
  'Riot Vanguard': 'riot',
  'Roblox Player for User': 'roblox',
  'Battle.net': 'battlenet',
  'Skype version 8.110': 'skype',
  CCleaner: 'ccleaner',
  'Avast Free Antivirus': 'antivirus',
  'McAfee LiveSafe': 'antivirus',
  'WebAdvisor by McAfee': 'antivirus',
};

const parts = [
  'Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.38.33135',
  'Microsoft .NET Runtime - 8.0.1 (x64)',
  'Microsoft Windows Desktop Runtime - 8.0.1 (x64)',
  'Microsoft Edge WebView2 Runtime',
  'Microsoft Edge Update',
  'Microsoft Update Health Tools',
  'Teams Machine-Wide Installer',
  'Windows Software Development Kit - Windows 10.0.22621.2428',
  'Epic Games Launcher Prerequisites (x64)',
  'Epic Online Services',
  'NVIDIA Graphics Driver 546.33',
  'NVIDIA PhysX System Software 9.21.0713',
  'Realtek High Definition Audio Driver',
  'Intel® Graphics Command Center',
  'OpenAL',
  'Dell Touchpad',
  'Lenovo EasyCamera',
];

const unknown = [
  'GitHub Desktop',
  'Chrome Remote Desktop Host',
  'Notion Calendar 1.2',
  'Skype for Business Basic 2016',
  'Slacker Radio',
  'Steamworks Common',
  'Zoomify',
  'Minecraft for Windows',
  'Visual Studio Tools for Applications',
];

test('every program has the fields the scanner needs', () => {
  assert.equal(new Set(map.programs.map((entry) => entry.id)).size, map.programs.length);
  for (const entry of map.programs) {
    assert.match(entry.id, /^[a-z0-9-]+$/);
    assert.ok(entry.name && entry.note, entry.id);
    assert.ok(map.ways[entry.way], entry.id);
    assert.ok(map.evidence[entry.evidence], entry.id);
    assert.equal(entry.target === null, entry.way === 'none', entry.id);
    assert.equal(entry.source === null, entry.evidence === 'none', entry.id);
    // Only a named reason says that something cannot work. A replacement is an offer beside it.
    if (['alternative', 'none'].includes(entry.way)) assert.ok(entry.reason, entry.id);
    if (entry.way === 'wine') assert.ok(entry.target === entry.name && !entry.reason, entry.id);
    else assert.equal(entry.offer, undefined, entry.id);
    // What reports speak against is never called ready.
    if (entry.doubt) assert.ok(entry.way === 'wine' && entry.source, entry.id);
    if (/does not work|cannot be loaded|closes soon|Bronze/.test(entry.note))
      assert.ok(entry.doubt, entry.id);
    if (entry.found) assert.match(entry.found, /^%USERPROFILE%\\\S/, entry.id);
    assert.ok(entry.signIn === undefined || map.signIns[entry.signIn], entry.id);
    if (entry.source) assert.ok(new URL(entry.source).protocol === 'https:', entry.id);
  }
});

test('the list does not claim a test that never happened', () => {
  assert.match(map.status, /tested on Universal OS yet/);
  for (const entry of map.programs) assert.equal(entry.tested, false, entry.id);
});

test('patterns work the same in JavaScript and PowerShell', () => {
  for (const { match } of [...map.programs, ...map.parts]) {
    assert.doesNotThrow(() => new RegExp(match, 'i'), match);
    assert.ok(match.startsWith('^'), match);
    // Letters of other alphabets, \d, \w, \s and groups other than (?!...) differ between the two.
    assert.match(match, /^[\x20-\x7e]+$/);
    assert.doesNotMatch(match, /\\[^b.+()]|\(\?[^!]/, match);
  }
});

test('each real name matches exactly the entry it should', () => {
  for (const [name, id] of Object.entries(names)) {
    assert.deepEqual(
      matching(map.programs, name).map((entry) => entry.id),
      [id],
      name,
    );
    assert.equal(matching(map.parts, name).length, 0, name);
  }
  assert.deepEqual(
    map.programs.filter((entry) => !Object.values(names).includes(entry.id)),
    [],
    'every entry needs a real name in this test',
  );
});

test('parts are left out and other names stay unknown', () => {
  for (const name of parts) {
    assert.equal(matching(map.parts, name).length, 1, name);
    assert.equal(matching(map.programs, name).length, 0, name);
  }
  for (const name of unknown) {
    assert.equal(matching([...map.programs, ...map.parts], name).length, 0, name);
  }
});

test('the scanner writes one file and never asks for secrets', () => {
  // Windows PowerShell 5.1 misreads other characters in a file without a byte order mark.
  assert.doesNotMatch(scanner, /[^ -~\n]/);
  assert.equal(scanner.match(/WriteAll|Out-File|Set-Content|Add-Content|Export-/g).length, 1);
  assert.doesNotMatch(scanner, /(Remove|Move|Copy|Rename|New|Set|Clear)-Item(Property)?\b/);
  assert.doesNotMatch(scanner, /key=clear|Login Data|places\.sqlite|DigitalProductId/i);
  assert.doesNotMatch(scanner, /Invoke-(WebRequest|RestMethod|Expression)|Net\.WebClient|Add-Type/);
});

test('the copy tool changes nothing on the computer it copies from', () => {
  assert.doesNotMatch(copier, /[^ -~\n]/);
  assert.doesNotMatch(copier, /(Remove|Move|Rename|Set|Clear)-Item(Property)?\b|Stop-Process/);
  assert.doesNotMatch(copier, /Invoke-(WebRequest|RestMethod|Expression)|Net\.WebClient|Add-Type/);
  // The only thing it may delete is a copy that did not work.
  assert.deepEqual(copier.match(/::Delete\([^)]*\)/g), ['::Delete($target)']);
  assert.match(copier, /reg\.exe" export/);
  assert.doesNotMatch(copier, /reg\.exe" (?!export)/);
});

test('data is named once, on both systems, and says what comes along', () => {
  const programs = map.programs.filter((program) => program.data);
  assert.ok(programs.length > 50);
  const places = programs.flatMap(({ data }) => data);
  for (const { id, way, data, signIn, dataNote } of programs) {
    assert.ok(data.length && dataNote && map.signIns[signIn], id);
    for (const { from, to, what } of data) {
      assert.match(from, /^%(APPDATA|LOCALAPPDATA|USERPROFILE|PROGRAMDATA)%\\\S/, id);
      assert.ok(what, id);
      if (to === null) continue;
      assert.equal(way, 'linux', `${id}: a place on Linux only helps the same program`);
      assert.match(to, /^~\/[^/]/, id);
      assert.doesNotMatch(to, /\.\.|\\/, id);
    }
  }
  for (const side of ['from', 'to']) {
    const named = places.map((place) => place[side]).filter(Boolean);
    assert.equal(new Set(named).size, named.length, side);
    const slash = side === 'to' ? '/' : '\\';
    for (const a of named)
      for (const b of named) assert.ok(a === b || !a.startsWith(b + slash), `${a} is inside ${b}`);
  }
});
