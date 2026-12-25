/** What the Office app knows: its four programs, the documents, and what else belongs to an office. */
import { dateText } from '../core/region.js';
import { call, system } from '../core/system.js';

/** The programs by the id of their app. `opens` is what people know the files as. */
export const officeApps = {
  writer: { docs: 'Documents', make: 'Document', opens: 'docx, doc, odt, rtf', color: '#2f7bf0' },
  tables: { docs: 'Tables', make: 'Table', opens: 'xlsx, xls, ods, csv', color: '#1fa35a' },
  slides: { docs: 'Slides', make: 'Presentation', opens: 'pptx, ppt', color: '#f07a1c' },
  pdf: { docs: 'PDF', make: '', opens: 'Read, sign, fill in, change', color: '#e0352f' },
};
export const isOfficeApp = (id) => Object.hasOwn(officeApps, id);
/** The app that the windows of a program belong to: the four programs are one app, Office. */
export const ownerOf = (id) => (isOfficeApp(id) ? 'office' : id);

/**
 * Programs on the web, by their ids in stores/web-apps.js. They are the apps of others, so they are
 * only fetched when somebody wants them.
 */
export const online = [
  {
    title: 'Microsoft',
    text: 'The free version of Microsoft’s own programs, for files that must look exactly as in Microsoft Office. It needs the internet and a Microsoft account, and your files are kept at Microsoft.',
    apps: {
      'web-microsoft-word': 'Word',
      'web-microsoft-excel': 'Excel',
      'web-microsoft-powerpoint': 'PowerPoint',
      'web-microsoft-onenote': 'Notebooks',
      'web-onedrive': 'Files in the cloud',
      'web-microsoft-teams': 'Chat and video calls',
      'web-microsoft-forms': 'Surveys and quizzes',
    },
  },
  {
    title: 'Google',
    text: 'Needs the internet and a Google account. Several people can write in one document at the same time.',
    apps: {
      'web-google-docs': 'Documents',
      'web-google-sheets': 'Tables',
      'web-google-slides': 'Slides',
      'web-google-drive': 'Files in the cloud',
      'web-google-meet': 'Video calls',
      'web-google-forms': 'Surveys and quizzes',
    },
  },
];

/** Built-in apps that an office needs too. */
export const alsoHere = {
  mail: 'E-mail from every provider',
  calendar: 'Days, weeks and dates',
  notes: 'Quick notes',
  reminders: 'Things to do',
};

/** Whole other office programs. They come from Flathub when somebody wants them. */
export const others = [
  {
    id: 'libreoffice',
    size: '335 MB to download, 811 MB on the disk',
    text: 'The oldest and most complete free office. Choose it for large or unusual files, for macros, for a database, and for old formats.',
  },
  {
    id: 'linux-org.onlyoffice.desktopeditors',
    name: 'ONLYOFFICE',
    maker: 'Ascensio System SIA',
    about: 'Documents, tables, slides and PDF',
    size: '416 MB to download, 1.1 GB on the disk',
    text: 'Works and looks much like Microsoft Office. Choose it for files that go back and forth with people who use Microsoft Office.',
  },
];

/* ---------- Programs and documents ---------- */

const hour = 3_600_000;
const sample = (name, path, app, ago) => ({ name, path, app, modified: Date.now() - ago * hour });
const samples = [
  sample('Project plan.docx', 'Documents/Project plan.docx', 'writer', 2),
  sample('Budget 2027.xlsx', 'Documents/Money/Budget 2027.xlsx', 'tables', 5),
  sample('خطاب رسمي.docx', 'Documents/خطاب رسمي.docx', 'writer', 27),
  sample('Team meeting.pptx', 'Documents/Team meeting.pptx', 'slides', 50),
  sample('Contract.pdf', 'Downloads/Contract.pdf', 'pdf', 75),
  sample('Addresses.csv', 'Downloads/Addresses.csv', 'tables', 700),
];

/** `apps` are the programs that are there. They come in a package of their own. */
export const office = { apps: null, documents: [], loaded: false, problem: '' };

/** Asks again what is there. Answers whether something changed. */
export async function readOffice() {
  const before = JSON.stringify(office);
  try {
    const [status, documents] = system
      ? await Promise.all([call('office.status'), call('office.recent')])
      : [{ apps: Object.keys(officeApps) }, samples];
    Object.assign(office, { apps: status.apps, documents, loaded: true, problem: '' });
  } catch (error) {
    Object.assign(office, { apps: office.apps ?? [], loaded: true, problem: error.message });
  }
  return JSON.stringify(office) !== before;
}

/** The documents of one app, or all with "home". */
export const documentsOf = (place) =>
  office.documents.filter(({ app }) => place === 'home' || app === place);

/** "Documents › Money", or "Home" for a file that is in no folder. */
export const folderOf = (path) => path.split('/').slice(0, -1).join(' › ') || 'Home';

/** "Today", "Yesterday", or the day. */
export function dayOf(time, now = Date.now()) {
  const start = new Date(now).setHours(0, 0, 0, 0);
  if (time >= start) return 'Today';
  if (time >= new Date(start).setDate(new Date(start).getDate() - 1)) return 'Yesterday';
  const year = new Date(time).getFullYear() === new Date(now).getFullYear() ? undefined : 'numeric';
  return dateText(new Date(time), { month: 'long', day: 'numeric', year });
}

/** "Letter.docx - Word Processor" is about the letter. `program` is the name of the program. */
export function documentName(title, program) {
  const [name, end] = [title.slice(0, -program.length).trimEnd(), title.slice(-program.length)];
  if (end !== program || !/[-–—|]$/.test(name)) return title.trim() || program;
  return name.slice(0, -1).trim() || program;
}

/** Something to do before a program of Office starts, whoever starts it. */
let prepare = async () => {};
export const onBeforeDocument = (listener) => (prepare = listener);

/** Files that the four programs open. The same ends are in system/src/office.rs. */
const ENDS = /\.(doc[xm]?|dot[xm]|odt|rtf|xls[xmb]?|xlt[xm]|ods|csv|tsv|ppt[xm]?|potx|ppsx|pdf)$/i;
/** To call before a file or an app is opened in another way than below. */
export const beforeOpening = async (what) => {
  if (isOfficeApp(what) || ENDS.test(what)) await prepare();
};

export async function openDocument(app, path) {
  await prepare();
  return call('office.open', app, ...(path ? [path] : []));
}
