import assert from 'node:assert/strict';
import test from 'node:test';
import { inward, merged, outward, together } from '../shell/src/data/note-sync.js';
import { textOf } from '../shell/src/core/note-text.js';

const note = (id, text, more) => ({ id, text, format: 1, made: 1000, changed: 2000, ...more });
const RICH =
  '## Trip\n\nSee **you** *there* & <now>\n\n- [ ] Pack\n- [x] Pay\n  - Socks\n1. One\n2. Two\n![](a.webp)\nالسلام عليكم';

test('a note goes to mail and comes back', () => {
  const { text, title } = outward(note(1, RICH), 'mail');
  assert.equal(title, 'Trip');
  assert.ok(
    text.startsWith(
      '<b>Trip</b><div><br></div><div>See <b>you</b> <i>there</i> &#38; &#60;now&#62;</div>',
    ),
  );
  assert.ok(text.includes('<div>☐ Pack</div><div>☑ Pay</div><div>&nbsp;&nbsp;• Socks</div>'));
  assert.ok(text.includes('<div>[Picture]</div>') && !text.includes('a.webp'));
  assert.equal(
    textOf(inward(text, 'mail')),
    RICH.replace('## Trip', '**Trip**').replace('![](a.webp)', '[Picture]'),
  );
});

test('html of other programs keeps its words', () => {
  const read = (html) => textOf(inward(html, 'mail'));
  assert.equal(
    read(
      '<html><head><title>x</title><style>p{}</style></head>\r\n<body style="a>b">Milk<div>and\r\n eggs</div><div><br></div><p>End&#33;&nbsp;&copy;</p></body></html>',
    ),
    'Milk\nand eggs\n\nEnd! &copy;',
  );
  assert.equal(
    read('<ul class="Apple-dash-list"><li>a</li><li>b<ul><li>c</li></ul></li></ul><ol><li>d</ol>'),
    '- a\n- b\n  - c\n1. d',
  );
  assert.equal(
    read('<h1>Big</h1>go <a href="https://a.b/">here</a>, <a href="https://a.b/">https://a.b</a>'),
    '## Big\ngo here (https://a.b/), https://a.b',
  );
  // A number that begins no list is not written anew.
  assert.equal(
    read('7. May<div>1. one</div><div>2. two</div><div>9. x</div>'),
    '7\\. May\n1. one\n2. two\n9\\. x',
  );
  assert.equal(read('1 < 2<div>*a*</div>'), '1 < 2\n\\*a\\*');
});

for (const way of ['mail', 'cloud'])
  test(`what a phone changed comes into the note and nothing else goes (${way})`, () => {
    const mine = note(1, RICH);
    const { text } = outward(mine, way);
    assert.equal(merged(mine, text, way), RICH, 'the same text changes nothing');
    const tick = way === 'mail' ? ['☐ Pack', '☑ Pack'] : ['[ ] Pack', '[x] Pack'];
    const name = way === 'mail' ? ['Trip</b>', 'Holiday</b>'] : ['# Trip', '# Holiday'];
    const news = text
      .replace(...tick)
      .replace(...name)
      .replace('السلام عليكم', 'السلام');
    assert.equal(
      merged(mine, news, way),
      RICH.replace('[ ] Pack', '[x] Pack')
        .replace('Trip', 'Holiday')
        .replace('السلام عليكم', 'السلام'),
    );
    // Somebody deletes the words that stand for the picture, and the picture stays.
    const less = text.replace(/<div>\[Picture\]<\/div>|\\\[Picture\\\]/, '');
    assert.notEqual(less, text);
    assert.ok(merged(mine, less, way).includes('![](a.webp)'));
    assert.ok(merged(mine, '', way).includes('![](a.webp)'));
  });

/** Both sides, with the smallest server there can be. */
function lab(notes, way = 'mail') {
  let count = 0;
  const side = {
    notes,
    known: {},
    there: { way, book: 'b1', whole: true, items: [] },
    both: [],
    find: (id) => side.notes.find((one) => one.id === id),
    item: (words) => side.there.items.find(({ text }) => text.includes(words)),
    edit(id, more) {
      side.notes = side.notes.map((one) => (one.id === id ? { ...one, ...more } : one));
    },
    change(item, text) {
      Object.assign(item, { text, mark: `${item.mark}+`, changed: 9 });
    },
    go({ loses = false } = {}) {
      const done = together(side.notes, side.known, side.there, {
        newUid: () => `U${++count}`,
        now: 5000,
      });
      side.notes = done.notes;
      side.known = done.links;
      side.both.push(...done.both);
      side.last = done;
      for (const { link, ...put } of done.puts) {
        if (loses) continue;
        const { items } = side.there;
        assert.ok(!put.text.includes('secret'), 'a locked note never leaves');
        const old = items.findIndex(({ uid }) => uid === put.uid);
        const item = { ...put, mark: `m${++count}` };
        if (old < 0) items.push(item);
        else {
          assert.equal(items[old].mark, put.mark);
          assert.ok(!items[old].more);
          items[old] = item;
        }
        side.known.links[put.uid] = link;
      }
      for (const { uid } of done.deletes) {
        side.there.items = side.there.items.filter((item) => item.uid !== uid);
        delete side.known.links[uid];
      }
      return done;
    },
    rests() {
      const { puts, deletes, both } = side.go();
      assert.deepEqual([puts.length, deletes.length, both.length], [0, 0, 0]);
    },
  };
  return side;
}

test('notes go out and changes come in', () => {
  const side = lab([
    note(1, 'one'),
    note(2, 'two\n![](a.webp)'),
    note(3, 'secret', { locked: { ring: 1 } }),
    note(4, 'gone', { deleted: 5 }),
    note(5, ''),
  ]);
  side.go();
  assert.equal(side.there.items.length, 2);
  side.rests();
  side.edit(1, { text: 'one more' });
  side.go();
  assert.equal(side.item('one').text, 'one more');
  side.change(side.item('two'), 'two<div>three</div>');
  side.there.items.push({ uid: 'P', mark: 'p', text: 'phone', changed: 8, made: 7 });
  side.go();
  assert.equal(side.find(2).text, 'two\nthree\n![](a.webp)');
  assert.equal(side.notes.length, 6);
  const phone = side.notes.find(({ text }) => text === 'phone');
  assert.deepEqual([phone.changed, phone.made], [8000, 7000]);
  side.rests();
});

test('both stay when both sides changed', () => {
  const side = lab([note(1, 'one\n![](a.webp)')]);
  side.go();
  side.edit(1, { text: 'ours\n![](a.webp)' });
  side.change(side.item('one'), 'theirs');
  side.go();
  assert.deepEqual(side.both, ['ours']);
  assert.equal(side.find(1).text, 'ours\n![](a.webp)');
  assert.ok(side.notes.some(({ text }) => text === 'theirs'));
  assert.ok(side.item('theirs') && side.item('ours'));
  side.rests();
  // The server took another text in the moment when ours was on its way.
  side.change(side.item('ours'), 'faster');
  side.item('faster').conflict = true;
  side.go();
  assert.ok(side.item('faster') && side.item('ours'));
  side.rests();
});

test('a change that did not arrive is still a change', () => {
  const side = lab([note(1, 'one')]);
  side.go();
  side.edit(1, { text: 'two' });
  side.go({ loses: true });
  assert.equal(side.find(1).text, 'two');
  side.go();
  assert.equal(side.there.items.length, 1);
  assert.equal(side.item('two').text, 'two');
});

test('what cannot be written over is kept beside', () => {
  const side = lab([]);
  side.there.items.push({ uid: 'P', mark: 'p', text: 'cat<img src="x">', more: true, changed: 8 });
  side.go();
  const { id } = side.notes[0];
  side.edit(id, { text: 'dog' });
  side.go();
  assert.ok(side.item('<img') && side.item('dog'));
  side.rests();
});

test('deletions go both ways, and never by mistake', () => {
  const side = lab([1, 2, 3, 4].map((id) => note(id, `note ${id}`)));
  side.go();
  side.edit(1, { deleted: 7 });
  side.there.items = side.there.items.filter(({ text }) => text !== 'note 2');
  side.go();
  assert.equal(side.there.items.length, 2);
  assert.equal(side.find(2).deleted, 5000, 'it can still come back');

  // Deleted here and changed there: the change counts more.
  side.edit(3, { deleted: 7 });
  side.change(side.item('note 3'), 'note 3 new');
  side.go();
  assert.ok(side.notes.some(({ text, deleted }) => text === 'note 3 new' && !deleted));
  // Changed here and deleted there.
  side.edit(4, { text: 'note 4 new' });
  side.there.items = side.there.items.filter(({ text }) => text !== 'note 4');
  side.go();
  assert.ok(side.item('note 4 new') && !side.find(4).deleted);

  // Notes that are missing here without a word come back, and one that was emptied goes.
  side.notes = [];
  side.go();
  assert.equal(side.notes.length, 2);
  const [uid] = Object.entries(side.known.links).find(([, { id }]) => id === side.notes[0].id);
  side.known.links[uid].gone = true;
  side.notes = side.notes.slice(1);
  side.go();
  assert.equal(side.there.items.length, 1);
  side.rests();
});

test('a locked note goes from the server and stays here', () => {
  const side = lab([note(1, 'one')]);
  side.go();
  side.edit(1, { text: 'one', locked: { ring: 1 } });
  const { deletes } = side.go();
  assert.equal(deletes[0].forGood, true);
  assert.equal(side.there.items.length, 0);
  assert.ok(!side.find(1).deleted);
  side.rests();
});

test('another account, or another place there, deletes nothing', () => {
  const texts = ['a', 'b', 'c', 'd', 'e'];
  const side = lab(texts.map((text, at) => note(at + 1, text)));
  side.go();
  side.there.items = [];
  side.go();
  assert.equal(side.there.items.length, 5);
  assert.ok(side.notes.every(({ deleted }) => !deleted));
  side.there = {
    ...side.there,
    book: 'b2',
    items: [{ uid: 'X', mark: 'x', text: 'a\r\n', changed: 3 }],
  };
  side.go();
  assert.equal(side.there.items.length, 5, 'a note that is there already is not sent again');
  assert.equal(side.notes.length, 5);
  side.rests();
});
