# Languages

The interface is written in English. Another language is one file in `shell/languages`, such as `ar.json`, and Arabic is the first one. People choose it in System Settings › Language & Region, or in the first step of the installer. What has no translation yet stays in English.

## How it works

The code of the shell knows nothing about languages. `shell/src/core/language.js` looks up every text that comes onto the page before it is painted, together with the names that a screen reader says. In English this part does not run at all, and no language file is read. In another language the file is read once, and a copy of it is kept with the settings, so the first picture after a start is right.

A language from right to left turns the whole desktop around. The styles still say `left` and `right`, and `shell/src/core/mirror.js` exchanges them once. The dock, the calculator, the buttons of the player and code keep their direction. The buttons in the frames of other apps move as well, because the program of the system changes the settings of the compositor.

Names of files, messages and all else that people wrote are never looked up. In the code these places have `dir="auto"` or `translate="no"`. Keep that when you add a new one. A sentence of ours with such a name in it, for example the title of a question, has `dir="auto" data-ours`: it is looked up, and the name in it stays as it is.

Real apps follow the language when they are opened the next time, as far as they have it.

The locked screen is a program of its own. The shell gives it the words that it needs, see `shell/src/data/lock-words.js`. It joins Arabic letters by itself. A script that needs more than that stays in English there.

## Add or improve a language

1. Copy `ar.json` to a new file with the short name of your language, and add it to `shell/src/data/languages.js`.
2. Translate. The key is the English text exactly as it is in the code.
3. Run `node scripts/language.mjs ar` to see how much is there and which texts are gone, or `node scripts/language.mjs ar missing` for the ones without a translation. It looks at the shell and at the messages of the system in `system/src`.
4. Run `npm test`. It checks that every translation has the holes of its text.

```json
{
  "dir": "rtl",
  "words": {
    "Open": "فتح",
    "Quit {t}": "إنهاء {}",
    "Move {} to {}": "نقل إلى {2}: {1}",
    "{} files": { "one": "ملف واحد", "two": "ملفان", "few": "{} ملفات", "other": "{} ملف" }
  }
}
```

- `{}` is a hole for a name or a number, and `{t}` one whose text is translated too. A size such as "21 GB" and a whole sentence are translated in both. `{1}` and `{2}` change the order.
- A text that counts can have one translation for each kind of number, with the names of [`Intl.PluralRules`](https://developer.mozilla.org/docs/Web/JavaScript/Reference/Global_Objects/Intl/PluralRules).

## Not translated

The start of the computer, the question of an encrypted disk and descriptions of apps in the Store are in English.
