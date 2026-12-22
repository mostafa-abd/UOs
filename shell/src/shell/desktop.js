import { $, on } from '../core/dom.js';
import { diskIcon, folderIcon } from '../art/icons.js';
import { renderDesktopWidgets } from './widgets.js';

export function renderDesktop() {
  $('#desktop-icons').innerHTML = `
    <button ${on('files:go', 'home')}>${diskIcon()}<span>System Disk</span></button>
    <button ${on('files:go', 'documents')}>${folderIcon('documents')}<span>Documents</span></button>`;
  renderDesktopWidgets();
}
