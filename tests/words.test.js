import assert from 'node:assert/strict';
import test from 'node:test';
import {
  languageName,
  languages,
  pieces,
  plainText,
  readMeanings,
  readTranslation,
} from '../shell/src/data/words.js';

test('a piece of a page becomes plain words', () => {
  assert.equal(
    plainText(
      '<style data-x="1">.a{color:red}</style><a href="/wiki/eye">Eye</a>&nbsp;&amp;  <b>ear</b>',
    ),
    'Eye & ear',
  );
  assert.equal(
    plainText('It&#39;s &lt;b&gt; &#x41; &unknown; &#99999999;'),
    "It's <b> A &unknown; &#99999999;",
  );
});

test('meanings are read with English first, and empty ones are left out', () => {
  const answer = {
    ar: [{ partOfSpeech: 'Noun', language: 'Arabic', definitions: [{ definition: 'book' }] }],
    en: [
      {
        partOfSpeech: 'Noun',
        language: 'English',
        definitions: [
          { definition: '' },
          { definition: '<a>Paper</a> pages', examples: ['a good <b>book</b>', 'two', 'three'] },
          { definition: 'Paper pages' },
        ],
      },
      { partOfSpeech: 'Verb', language: 'English', definitions: [{ definition: '' }] },
    ],
  };
  assert.deepEqual(readMeanings(answer), [
    {
      language: 'English',
      parts: [
        {
          kind: 'Noun',
          meanings: [{ text: 'Paper pages', examples: ['a good book', 'two'] }],
        },
      ],
    },
    {
      language: 'Arabic',
      parts: [{ kind: 'Noun', meanings: [{ text: 'book', examples: [] }] }],
    },
  ]);
});

test('a long text is cut after sentences, and nothing of it gets lost', () => {
  assert.deepEqual(pieces('One. Two. Three.', 10), ['One. Two. ', 'Three.']);
  assert.deepEqual(pieces('First line\n\nSecond', 100), ['First line', '\n\n', 'Second']);
  const long = `${'كلمة طويلة جدا '.repeat(60)}\n${'x'.repeat(1200)}. End`;
  const parts = pieces(long);
  assert.equal(parts.join(''), long);
  assert.ok(parts.every((part) => new TextEncoder().encode(part).length <= 450));
});

test('a translation is read, and a full day is told', () => {
  assert.deepEqual(
    readTranslation({
      responseData: { translatedText: 'C&#39;est bien', detectedLanguage: 'en' },
      responseStatus: 200,
    }),
    { text: "C'est bien", from: 'en' },
  );
  const full = { translatedText: 'MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS' };
  assert.throws(() => readTranslation({ responseData: full, responseStatus: 200 }), /today/);
  assert.throws(() => readTranslation({ responseStatus: '403' }), /could not/);
  assert.throws(() => readTranslation({}), /could not/);
});

test('every language has a name', () => {
  assert.ok(languages.every((code) => languageName(code) !== code));
  assert.equal(languageName('ar'), 'Arabic');
});
