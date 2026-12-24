/**
 * Known Windows programs that cost nothing or can be tried, with their names in the list of winget.
 * They are on the front of the Microsoft Store here, and scripts/test-apps installs and starts each
 * of them in Wine, so stores/tested.json says how they do.
 *
 * [id at winget, name, maker, what it does, kind]
 */
export const windowsApps = [
  ['Notepad++.Notepad++', 'Notepad++', 'Don Ho', 'Text and code editor', 'development'],
  ['7zip.7zip', '7-Zip', 'Igor Pavlov', 'Packs and unpacks files', 'utilities'],
  ['RARLab.WinRAR', 'WinRAR', 'RARLAB', 'Makes and opens .rar and .zip files', 'utilities'],
  ['IrfanSkiljan.IrfanView', 'IrfanView', 'Irfan Skiljan', 'Fast picture viewer', 'media'],
  ['dotPDN.PaintDotNet', 'paint.net', 'dotPDN', 'Edits pictures with layers', 'media'],
  ['PeterPawlowski.foobar2000', 'foobar2000', 'Peter Pawlowski', 'Light music player', 'media'],
  ['AIMP.AIMP', 'AIMP', 'Artem Izmaylov', 'Music player and library', 'media'],
  ['Winamp.Winamp', 'Winamp', 'Llama Group', 'The classic music player', 'media'],
  ['Daum.PotPlayer', 'PotPlayer', 'Kakao', 'Video player with many options', 'media'],
  ['clsid2.mpc-hc', 'MPC-HC', 'clsid2', 'Light video player', 'media'],
  ['FlorianHeidenreich.Mp3tag', 'Mp3tag', 'Florian Heidenreich', 'Names and tags music', 'media'],
  ['FastStone.Viewer', 'FastStone Image Viewer', 'FastStone', 'Shows and sorts photos', 'media'],
  ['XnSoft.XnViewMP', 'XnView MP', 'XnSoft', 'Photos in 500 formats', 'media'],
  ['Bandisoft.Honeyview', 'Honeyview', 'Bandisoft', 'Quick picture viewer', 'media'],
  ['MediaArea.MediaInfo.GUI', 'MediaInfo', 'MediaArea', 'What is in a media file', 'media'],
  ['SumatraPDF.SumatraPDF', 'Sumatra PDF', 'Krzysztof Kowalczyk', 'Light PDF reader', 'office'],
  [
    'TrackerSoftware.PDF-XChangeEditor',
    'PDF-XChange Editor',
    'PDF-XChange',
    'Edits PDFs',
    'office',
  ],
  ['Foxit.FoxitReader', 'Foxit PDF Reader', 'Foxit', 'Reads and signs PDFs', 'office'],
  ['Cyanfish.NAPS2', 'NAPS2', 'Ben Olden-Cooligan', 'Scans to PDF', 'office'],
  ['TeXstudio.TeXstudio', 'TeXstudio', 'Benito van der Zander', 'Writes LaTeX', 'office'],
  ['Ghisler.TotalCommander', 'Total Commander', 'Ghisler', 'Files in two panes', 'utilities'],
  ['Bandisoft.Bandizip', 'Bandizip', 'Bandisoft', 'Packs and unpacks files', 'utilities'],
  ['voidtools.Everything', 'Everything', 'voidtools', 'Finds files by name at once', 'utilities'],
  ['WinDirStat.WinDirStat', 'WinDirStat', 'WinDirStat Team', 'What fills a disk', 'utilities'],
  [
    'TGRMNSoftware.BulkRenameUtility',
    'Bulk Rename Utility',
    'TGRMN',
    'Renames many files',
    'utilities',
  ],
  ['Greenshot.Greenshot', 'Greenshot', 'Greenshot', 'Pictures of the screen', 'utilities'],
  ['DominikReichl.KeePass', 'KeePass', 'Dominik Reichl', 'Keeps passwords in a file', 'utilities'],
  [
    'AutoHotkey.AutoHotkey',
    'AutoHotkey',
    'AutoHotkey',
    'Scripts for keys and windows',
    'utilities',
  ],
  ['WinMerge.WinMerge', 'WinMerge', 'WinMerge', 'Compares files and folders', 'development'],
  ['PuTTY.PuTTY', 'PuTTY', 'Simon Tatham', 'Connects to servers with SSH', 'development'],
  ['WinSCP.WinSCP', 'WinSCP', 'Martin Prikryl', 'Copies files to and from servers', 'development'],
  ['MHNexus.HxD', 'HxD', 'Maël Hörz', 'Edits files byte by byte', 'development'],
  ['SublimeHQ.SublimeText.4', 'Sublime Text', 'Sublime HQ', 'Fast code editor', 'development'],
];
