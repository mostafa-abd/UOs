/** What the desktop watches about the computer while no window of Settings is open. */
import { initBatteryWatch } from './battery-watch.js';

export function initComputer() {
  initBatteryWatch();
}
