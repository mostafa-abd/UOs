import assert from 'node:assert/strict';
import { test } from 'node:test';
import { makerText } from '../shell/src/data/makers.js';

test('only a checked name is told as a fact', () => {
  assert.match(makerText({ is: 'known', name: 'Mozilla' }), /maker is <b dir="auto">Mozilla<\/b>/);
  assert.match(makerText({ is: 'claims', name: 'Mozilla' }), /calls itself .*Nobody has checked/);
  for (const is of ['unsigned', 'broken', 'unknown'])
    assert.doesNotMatch(makerText({ is, name: 'Mozilla' }), /Mozilla/);
  assert.equal(makerText(), '');
  assert.equal(makerText({ is: 'new' }), '');
});

test('a name cannot bring markup', () => {
  assert.doesNotMatch(makerText({ is: 'known', name: '<img src=x>' }), /<img/);
});
