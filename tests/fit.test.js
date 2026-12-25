import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { program, readRules, withRules } from '../scripts/fit-check.mjs';
import { sampleFit, verdicts } from '../shell/src/data/fit.js';

const rules = await readRules();
const text = (await readFile(program, 'utf8')).replaceAll('\r\n', '\n');
const cases = JSON.parse(await readFile('system/data/fit-cases.json', 'utf8'));

test('the check for Windows has the rules of the system', () => {
  assert.equal(text, withRules(text, rules), 'run "node scripts/fit-check.mjs"');
});

test('the check for Windows only reads, and nothing leaves the computer', () => {
  const words =
    /Invoke-(WebRequest|RestMethod)|Net\.|Set-(Item|Content)|New-Item|Out-File|Stop-|Start-|RunAs|curl/i;
  assert.doesNotMatch(text, words);
  // Its own note for the report about the battery is the only thing that it deletes.
  assert.equal(text.match(/Remove-Item/g).length, 1);
  // Windows reads the file with the letters of the country.
  assert.ok([...text].every((letter) => letter.charCodeAt(0) < 127));
});

test('the sample in the prototype says what the rules say', () => {
  assert.deepEqual([sampleFit.title, sampleFit.text], rules.answers[sampleFit.answer]);
  for (const { id, name, state, text: said } of sampleFit.parts) {
    const part = rules.parts.find((one) => one.id === id);
    assert.equal(part.name, name);
    assert.ok(part.rules.some((rule) => rule.state === state && rule.text === said));
    assert.ok(verdicts[state]);
  }
});

const shell = ['pwsh', 'powershell'].find(
  (name) => spawnSync(name, ['-NoProfile', '-Command', '1'], { encoding: 'utf8' }).status === 0,
);

test('PowerShell comes to the same answers', { skip: !shell && 'no PowerShell here' }, () => {
  const ask = `
    $env:UNIVERSAL_OS_CHECK_TEST = 1
    $text = [IO.File]::ReadAllText($env:CHECK_FILE)
    Invoke-Expression $text.Substring($text.IndexOf('#PS' + '#'))
    $table = $Rules | ConvertFrom-Json
    $cases = [IO.File]::ReadAllText($env:CHECK_CASES) | ConvertFrom-Json
    $answers = foreach ($case in $cases) {
      $found = Get-Answer $table $case.facts
      $marked = @{}
      foreach ($part in $found.parts) { if ($part.state -ne 'works') { $marked[$part.id] = $part.state } }
      @{ answer = $found.answer; marked = $marked }
    }
    $words = @(
      (Get-PciNumber 'PCI\\VEN_8086&DEV_24fd&SUBSYS_00108086&REV_78\\4&1'),
      (Get-WifiWord $table @('14E4:4365') $false), (Get-WifiWord $table @('14E4:4365', '8086:24FD') $false),
      (Get-WifiWord $table @('14C3:7927') $false), (Get-WifiWord $table @() $false), (Get-WifiWord $table @() $true),
      (Get-GraphicsWord $table @('10DE:1C8D', '8086:591B')), (Get-GraphicsWord $table @('10DE:1C8D')),
      ((Get-ProcessorNumber 'GenuineIntel' 'Intel64 Family 6 Model 42 Stepping 7') -join ' '),
      (Select-Disk @(@{ kind = 'disk'; size = 5e11 }, @{ kind = 'ssd'; size = 1.6e10 })).kind,
      (Select-Disk @(@{ kind = 'disk'; size = 5e11 }, @{ kind = 'ssd'; size = 6.4e10 })).kind
    )
    @{ answers = $answers; words = $words } | ConvertTo-Json -Depth 6 -Compress`;
  const env = { ...process.env, CHECK_FILE: program, CHECK_CASES: 'system/data/fit-cases.json' };
  const { stdout, stderr } = spawnSync(shell, ['-NoProfile', '-Command', ask], {
    encoding: 'utf8',
    env,
  });
  assert.equal(stderr, '');
  const { answers, words } = JSON.parse(stdout);
  answers.forEach((found, at) => {
    const { computer, answer, marked } = cases[at];
    assert.deepEqual(found, { answer, marked }, computer);
  });
  assert.equal(answers.length, cases.length);
  assert.deepEqual(words, [
    '8086:24FD',
    'closed',
    'works',
    'newer',
    'missing',
    'unknown',
    'free',
    'nvidia',
    'GenuineIntel 6 42',
    'disk',
    'ssd',
  ]);
});
