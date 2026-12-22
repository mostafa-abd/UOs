/** Sample file system shown by the Files app. */
export const folders = {
  home: {
    name: 'Home',
    items: [
      { name: 'Documents', kind: 'folder', target: 'documents' },
      { name: 'Downloads', kind: 'folder', target: 'downloads' },
      { name: 'Pictures', kind: 'folder', target: 'pictures' },
    ],
  },
  documents: {
    name: 'Documents',
    items: [
      { name: 'System plan.odt', kind: 'file', label: 'ODT', color: '#1c7fd6', size: '48 KB' },
      { name: 'Expenses.ods', kind: 'file', label: 'ODS', color: '#23803c', size: '22 KB' },
      { name: 'Release notes.txt', kind: 'file', label: 'TXT', color: '#6b6f78', size: '4 KB' },
    ],
  },
  downloads: {
    name: 'Downloads',
    items: [
      { name: 'npp-setup.exe', kind: 'installer', target: 'npp', size: '6 MB' },
      { name: '7z-setup.exe', kind: 'installer', target: '7z', size: '2 MB' },
      { name: 'Lecture.mp4', kind: 'file', label: 'MP4', color: '#d9541e', size: '310 MB' },
    ],
  },
  pictures: {
    name: 'Pictures',
    items: [
      { name: 'Dunes.png', kind: 'picture', target: 'dunes', size: '3 MB' },
      { name: 'Tide.png', kind: 'picture', target: 'tide', size: '1 MB' },
      { name: 'Bloom.png', kind: 'picture', target: 'bloom', size: '1 MB' },
      { name: 'Meadow.png', kind: 'picture', target: 'meadow', size: '1 MB' },
    ],
  },
  trash: { name: 'Trash', items: [] },
};
