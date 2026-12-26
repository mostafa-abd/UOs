#!/usr/bin/env python3
"""Makes shell/words/ar.txt and en.txt, the lists for correcting words while writing, and
ar-more.txt and en-more.txt, the words that many people write and that the dictionary lacks.

Usage: words.py ar|en FREQUENCIES HUNSPELL DICTIONARY
  FREQUENCIES  large_ar.msgpack.gz or large_en.msgpack.gz of wordfreq 3.1.1
  HUNSPELL     how hunspell is started, such as "hunspell" or "wsl hunspell"
  DICTIONARY   path without its ending, such as /usr/share/hunspell/ar

A word is corrected when it is one small step away from a frequent word. All that must not be
corrected although it is so near is found out here, once: other right words, dialect, names, and
words with two possible corrections. So the desktop does not need the whole dictionary."""
import collections
import gzip
import itertools
import pathlib
import re
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
ROWS = {
    'ar': ['ذضصثقفغعهخحجد', 'شسيبلاتنمكط', 'ئءؤرىةوزظ'],
    'en': ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'],
}
# How rare a word may be that others are corrected to: hundredths of a power of ten below one.
FOR_LETTERS = {'ar': 560, 'en': 0}
FOR_SLIPS = {'ar': 455, 'en': 500}
# So much more frequent has the better of two corrections to be.
CLEARLY = 70
SHORTEST_SLIP = 5
# A word that is this frequent is no mistake only because the dictionary lacks it.
FOR_MORE = 640


def frequencies(path):
    """The file is a list for each frequency, packed with MessagePack."""
    data, at = gzip.open(path).read(), 0

    def number(size):
        nonlocal at
        at += size
        return int.from_bytes(data[at - size : at], 'big')

    def one():
        nonlocal at
        kind = number(1)
        if kind < 0x80 or 0xCC <= kind <= 0xCE:
            return kind if kind < 0x80 else number(1 << (kind - 0xCC))
        if kind < 0x90:
            return {one(): one() for _ in range(kind & 15)}
        if kind < 0xA0 or kind in (0xDC, 0xDD):
            return [one() for _ in range(kind & 15 if kind < 0xA0 else number(2 if kind == 0xDC else 4))]
        size = kind & 31 if kind < 0xC0 else number({0xD9: 1, 0xDA: 2, 0xDB: 4}[kind])
        at += size
        return data[at - size : at].decode()

    return {word: rare for rare, words in enumerate(one()[1:]) for word in words}


def neighbours(rows):
    """A key and the ones beside it, also in the rows above and below, which begin further right."""
    near = collections.defaultdict(set)
    places = {key: (row, at + row * 0.4) for row, keys in enumerate(rows) for at, key in enumerate(keys)}
    for one, (row, at) in places.items():
        for other, (row2, at2) in places.items():
            if one != other and (row == row2 and abs(at - at2) < 1.5 or abs(row - row2) == 1 and abs(at - at2) < 0.7):
                near[one].add(other)
    return near


def fold(word):
    """What is the same for people in a hurry: every alef, and ه with ة, ى with ي at the end."""
    word = re.sub('[أإآ]', 'ا', word)
    return word[:-1] + {'ى': 'ي', 'ة': 'ه'}.get(word[-1], word[-1])


def unfold(word):
    """All ways to write a word that are the same then."""
    alefs = [at for at, letter in enumerate(word) if letter in 'اأإآ'][:3]
    ends = {'ى': 'ىي', 'ي': 'ىي', 'ة': 'ةه', 'ه': 'ةه'}.get(word[-1], word[-1])
    for letters in itertools.product('اأإآ', repeat=len(alefs)):
        new = list(word)
        for at, letter in zip(alefs, letters):
            new[at] = letter
        for end in ends if len(word) > 1 and len(word) - 1 not in alefs else new[-1]:
            yield ''.join(new[:-1]) + end


def slips(word, near):
    """The mistakes of fingers that shell/src/data/correction.js undoes."""
    for at, letter in enumerate(word):
        yield word[: at + 1] + word[at:]
        if at and at + 1 < len(word) and letter != word[at + 1]:
            yield word[:at] + word[at + 1] + letter + word[at + 2 :]
        if at:
            for other in near[letter]:
                yield word[:at] + other + word[at + 1 :]


BEFORE = '(?:و|ف)?(?:ال|لل|هال|عال)?(?:ما|م)?(?:ب|ه|ح|ع|عم|ك|د|ل)?(?:ا|ي|ت|ن)?'
AFTER = '(?:وا|و|ي|ت|نا)?(?:ك|كي|كو|كم|ه|ها|هم|هن|نا|ني)?(?:لي|لك|لكو|له|لها|لهم|لنا)?(?:ش)?'


def is_dialect(word, known):
    """Such as هيقولولك: a known word with what people hang on it when they speak."""
    if len(word) < 4:
        return True
    for before in range(0, len(word) - 2):
        if not re.fullmatch(BEFORE, word[:before]):
            continue
        for after in range(len(word), max(before + 2, len(word) - 8), -1):
            if (before or after < len(word)) and word[before:after] in known and re.fullmatch(AFTER, word[after:]):
                return True
    return False


def unknown(words, hunspell, dictionary):
    words = sorted(words)
    answer = subprocess.run(
        [*hunspell.split(), '-i', 'UTF-8', '-d', dictionary, '-l'],
        input='\n'.join(words).encode(),
        capture_output=True,
        check=True,
    )
    return set(answer.stdout.decode().split())


def more_words(language, often, wrong, leave, typos, hunspell, dictionary):
    """Names, dialect and new words: what the spelling lets pass although hunspell does not know it."""
    rare = {word for word in wrong if often[word] < FOR_MORE and word not in typos}
    if language == 'en':
        # A word that only lacks its capital letter is wrong, and so is "didn" without its end.
        rare = {word for word in rare if "'" not in word and f"{word}'t" not in often}
        for change in (str.capitalize, str.upper):
            changed = unknown({change(word) for word in rare}, hunspell, dictionary)
            rare = {word for word in rare if change(word) in changed}
        return rare
    right = set(often) - wrong
    folds = {fold(word) for word in right}
    # Two words without the space between them: لايعرف.
    is_joined = lambda word: len(word) > 4 and word[:2] in ('لا', 'ما') and word[2:] in right
    return {word for word in rare if word in leave or fold(word) not in folds and not is_joined(word)}


def main(language, path, hunspell, dictionary):
    near = neighbours(ROWS[language])
    letters = re.compile('[\u0621-\u063a\u0641-\u064a]+' if language == 'ar' else "[a-z]+(?:'[a-z]+)?")
    often = {word: rare for word, rare in frequencies(path).items() if letters.fullmatch(word)}
    kinds = re.split(r'^\[(\w+)\]\n', (here / f'words/{language}.txt').read_text('utf-8'), flags=re.M)[1:]
    kinds = {name: re.sub('(?m)^#.*', '', text) for name, text in zip(kinds[::2], kinds[1::2])}
    leave = set(kinds['leave'].split())
    pairs = dict(line.split('=') for line in kinds['pairs'].split('\n') if line)

    wrong = unknown(often, hunspell, dictionary)
    typos = {*pairs, *kinds['wrong'].split()}
    known = {word: rare for word, rare in often.items() if word not in wrong and word not in pairs}

    # Alef with or without its hamza, and the ends of words.
    folded, targets = collections.defaultdict(list), {}
    for word, rare in known.items():
        folded[fold(word)].append(word)
        if rare <= FOR_LETTERS[language] and len(word) > 2:
            targets[word] = True
    for group in folded.values():
        first, second = group[0], group[1] if len(group) > 1 else None
        for word in group:
            clear = word == first and (not second or known[second] - known[first] >= CLEARLY)
            if word in targets and not clear:
                targets[word] = False
    near_letters = {way for word, fits in targets.items() if fits for way in unfold(word) if way != word}

    # Fingers beside the key. A word that many people write is none of these mistakes.
    by_slip = collections.defaultdict(list)
    for word, rare in known.items():
        if rare <= FOR_SLIPS[language] and len(word) >= SHORTEST_SLIP and "'" not in word:
            targets.setdefault(word, False)
            for way in slips(word, near):
                if len(way) >= SHORTEST_SLIP:
                    by_slip[way].append(word)
    base = {word for word, rare in often.items() if rare < 600 and len(word) > 2}
    unclear = {
        way
        for way, words in by_slip.items()
        if way not in near_letters and (way in often and (language == 'ar' or often[way] - often[words[0]] < 300)
        or len(words) > 1 and known[words[1]] - known[words[0]] < CLEARLY and words[1] != words[0]
        or language == 'ar' and is_dialect(way, base)
        or fold(way) in folded and language == 'ar')
    }
    near_all = near_letters | set(by_slip)
    right = near_all - unknown(near_all, hunspell, dictionary)
    if language == 'ar':
        # "اتكلم" is also "he spoke" and "speak", as people in Egypt say it. "إذهب" is a wrong "اذهب"
        # and not a wrong "أذهب". And few words end with ه, but the list lacks many with ة.
        odd = (('[وف]?ات', '[وف]?أت'), ('[وف]?إ', '[وف]?أ'), ('.*ة$', '.*ه$'), ('..?$|ال.$', ''))
        unclear |= {
            way
            for way in near_letters
            if any(re.match(wrong, way) and re.match(good, folded[fold(way)][0]) for wrong, good in odd)
        }
    leave = sorted((right | unclear | leave) & (near_all | leave) - set(pairs))

    # Slips are only corrected to the words before "|", and to those with ~ nothing else is.
    order = sorted(targets, key=lambda word: known[word])
    frequent = sum(known[word] <= FOR_SLIPS[language] for word in order)
    marked = [word if targets[word] else f'~{word}' for word in order]
    lines = [
        ' '.join([*marked[:frequent], '|', *marked[frequent:]]),
        ' '.join(leave),
        '\t'.join(f'{one}={other}' for one, other in pairs.items()),
    ]
    file = here.parent / f'shell/words/{language}.txt'
    file.write_text('\n'.join(lines) + '\n', 'utf-8', newline='\n')
    more = more_words(language, often, wrong, set(leave), typos, hunspell, dictionary)
    if language == 'ar':
        more |= unknown(set(kinds['leave'].split()), hunspell, dictionary)
    more = sorted(more, key=lambda word: (often.get(word, FOR_MORE), word))
    (file.parent / f'{language}-more.txt').write_text(' '.join(more) + '\n', 'utf-8', newline='\n')
    print(f'{len(more)} more words')
    print(f'{file}: {len(order)} words, {len(leave)} to leave, {len(pairs)} pairs, {file.stat().st_size / 1024:.0f} KB')


main(*sys.argv[1:])
