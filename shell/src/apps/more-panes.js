/** Panes about networks, safety, printers, storage and energy, and what each needs to start. */
import {
  connectionPane,
  initConnectionPane,
  knownPane,
  openConnectionPane,
} from './connection-pane.js';
import { accessOnePane, accessPane, initAccessPane, openAccessPane } from './access-pane.js';
import { initChooseFile } from './choose-file.js';
import { disksPane, initDisksPane, openDisksPane } from './disks-pane.js';
import { energyPane, initEnergyPane, openEnergyPane } from './energy-pane.js';
import { firewallPane, initFirewallPane, openFirewallPane } from './firewall-pane.js';
import { initModePane, modePane, openModePane } from './mode-pane.js';
import { checkPane, initNetworkCheck, openCheckPane } from './network-check.js';
import { initNetworkPane, networkPane, openNetworkPane } from './network-pane.js';
import { initPrintersPane, openPrintersPane, printerPane, printersPane } from './printers-pane.js';
import { initPrivacyPane, openPrivacyPane, privacyPane } from './privacy-pane.js';
import { initSharingPane, openSharingPane, sharingPane } from './sharing-pane.js';
import { initStartupPane, openStartupPane, startupPane } from './startup-pane.js';
import { initStoragePane, openStoragePane, storagePane } from './storage-pane.js';
import { initVpnPane, openVpnPane, vpnPane } from './vpn-pane.js';
import { initWarden } from './warden.js';
import { initWifiDialogs } from './wifi-dialogs.js';

/** These explain themselves in a browser too. */
export const morePanes = {
  connection: connectionPane,
  'known-networks': knownPane,
  vpn: vpnPane,
  firewall: firewallPane,
  'network-check': checkPane,
  printers: printersPane,
  printer: printerPane,
  storage: storagePane,
  startup: startupPane,
  disks: disksPane,
  sharing: sharingPane,
  privacy: privacyPane,
  access: accessPane,
  mode: modePane,
  'access-app': accessOnePane,
};

/** These take over the name of a pane with samples. */
export const realPanes = { network: networkPane, battery: energyPane };

const open = {
  network: openNetworkPane,
  connection: openConnectionPane,
  'known-networks': openConnectionPane,
  vpn: openVpnPane,
  firewall: openFirewallPane,
  'network-check': openCheckPane,
  printers: openPrintersPane,
  battery: openEnergyPane,
  storage: openStoragePane,
  startup: openStartupPane,
  disks: openDisksPane,
  sharing: openSharingPane,
  privacy: openPrivacyPane,
  mode: openModePane,
  'access-app': openAccessPane,
};

/** Gets what a pane needs when it opens. */
export const openMorePane = (id) => open[id]?.(id);

/** `paneOf` says which pane is open, or null. */
export function initMorePanes(paneOf) {
  initWarden();
  initChooseFile();
  initWifiDialogs();
  initConnectionPane();
  initNetworkPane();
  initVpnPane();
  initFirewallPane();
  initNetworkCheck();
  initEnergyPane();
  initStoragePane();
  initStartupPane();
  initDisksPane();
  initSharingPane();
  initPrivacyPane();
  initModePane();
  initAccessPane();
  initPrintersPane(() => ['printers', 'printer'].includes(paneOf()));
}
