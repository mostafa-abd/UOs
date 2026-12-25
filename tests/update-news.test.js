import assert from 'node:assert/strict';
import { test } from 'node:test';
import { newsOf } from '../shell/src/shell/update-news.js';

const update = { what: 'update', time: 100, from: '0.1.0', version: '0.2.0', count: 3 };

test('a restart is asked for once, and what is new is told after it', () => {
  const waiting = { restart: true, history: [update] };
  const first = newsOf(waiting);
  assert.equal(first.kind, 'restart');
  assert.equal(newsOf(waiting, { restart: first.key }), null);
  const done = { history: [update] };
  const news = newsOf(done, { restart: 100 });
  assert.equal(news.title, 'This is Universal OS 0.2.0');
  assert.equal(newsOf(done, { restart: 100, version: news.key }), null);
  // Only parts of Debian: nobody needs to read about it.
  assert.equal(newsOf({ history: [{ ...update, version: '0.1.0' }] }), null);
});

test('nothing is said while it works, and nothing about what comes by itself', () => {
  assert.equal(newsOf(null), null);
  assert.equal(newsOf({ running: true, restart: true, history: [update] }), null);
  assert.equal(newsOf({ found: { count: 3 }, automatic: true, checked: 1 }), null);
});

test('who wants to be asked is asked, at most once a day', () => {
  const state = {
    found: { version: '0.3.0', count: 2, bytes: 5e6 },
    automatic: false,
    checked: 90000,
  };
  const news = newsOf(state);
  assert.deepEqual(
    news.actions.map(([name]) => name),
    ['now', 'night', 'later'],
  );
  assert.match(news.text, /0\.3\.0 and 1 other part .* 5 MB/);
  assert.equal(newsOf({ ...state, checked: 95000 }, { found: news.key }), null);
  assert.ok(newsOf({ ...state, checked: 180000 }, { found: news.key }));
  assert.equal(newsOf({ ...state, waits: 5 }), null);
});

test('an update that was taken back is said first', () => {
  const state = {
    undone: { time: 7, text: 'It was interrupted' },
    restart: true,
    history: [update],
  };
  assert.equal(newsOf(state).kind, 'undone');
  assert.equal(newsOf(state, { undone: 7 }).kind, 'restart');
});
