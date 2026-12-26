import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const options = { skip: process.platform !== 'win32' && 'needs Windows PowerShell' };
const helper = fileURLToPath(new URL('helpers/move-space.ps1', import.meta.url));

test('the space for the replacement is counted as the installer counts it', options, () => {
  const words = ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', helper];
  const run = spawnSync('powershell.exe', words, { encoding: 'utf8' });
  assert.equal(run.stderr, '');
  const seen = JSON.parse(run.stdout);
  assert.equal(seen.Files, '5 False', 'kept files on the drive of Windows, decided or not');
  assert.equal(seen.InKept, '10 False', 'a part in a kept folder shares its space');
  assert.equal(seen.OutKept, '10 False', 'also when it is not in the package');
  assert.equal(seen.Nearest, '13 False', 'the nearest folder decides');
  assert.equal(seen.OtherDrive, '2 False', 'a kept folder on another drive changes nothing');
  assert.equal(seen.InLeft, '3 False');
  assert.equal(seen.Away, '5 False', 'a part on another drive is copied too');
  // D: is built in and waits. G: can be pulled out and counts.
  assert.deepEqual(seen.Later, ['7 False', '3']);
  assert.deepEqual(seen.LaterNoData, ['1 False', '0']);
  assert.equal(seen.AwayOut, '2 False', 'a part on another drive is taken as a whole');
  assert.equal(seen.NoData, '1 False');
  assert.equal(seen.NotKept, '0 False');
  assert.deepEqual([seen.Locked, seen.NoPassword], ['3.5 False', '3 False']);
  // Left behind, kept, and kept without the folder that it lies in.
  assert.deepEqual(seen.Temporary, ['10 False', '19 False', '7 False']);
  // The largest first, without the room of the package on E:, and only from 1 GB.
  assert.deepEqual(seen.Rooms, ['F: 28', 'E: 25', 'D: 3']);
  assert.equal(seen.Open, '0 True');
  // The installer keeps it as a part of C:\Old. Program Files goes with Windows.
  assert.deepEqual(seen.Between, ['C:\\Old\\Game']);
  assert.deepEqual(seen.Required, [16, 16, 16.08, 22.2, 73.2]);
  assert.deepEqual([seen.Available, seen.None], [18, 0]);
  assert.deepEqual(seen.Fits, { Required: 16, Available: 16, Missing: 0 });
  assert.deepEqual(seen.ByOne, { Required: 16, Available: 15, Missing: 1 });
  assert.deepEqual(seen.Real, { Required: 37, Available: 22, Missing: 14 });
});
