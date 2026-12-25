/** What the desktop watches about the computer while no window of Settings is open. */
import { initBatteryWatch } from './battery-watch.js';
import { initStartup } from './startup.js';
import { initTidy } from './tidy.js';
import { initUsesSigns } from './uses-signs.js';
import { initVpnMenu } from './vpn-menu.js';

export function initComputer() {
  initBatteryWatch();
  initStartup();
  initTidy();
  initUsesSigns();
  initVpnMenu();
}
