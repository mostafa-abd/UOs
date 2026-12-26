"""What somebody chose for the terminal. The bridge writes it, see system/src/terminal.rs."""
import json
import os
import re

SETTINGS = '.config/universal-os/terminal.json'
LANGUAGES = os.environ.get('UNIVERSAL_OS_LANGUAGES', '/usr/share/universal-os/languages')
FAMILY, SIZE = 'monospace', 10.5
BACK, FRONT = '#1e1e22', '#e8e8ea'
COLORS = (
    '#242424 #f62b5a #47b413 #e3c401 #24acd4 #f2affd #13c299 #e6e6e6 '
    '#616161 #ff4d51 #35d450 #e9e836 #5dc5f8 #feabf2 #24dfc4 #ffffff'
).split()


def read_json(path):
    """An object, or an empty one for all that cannot be read."""
    try:
        with open(path, encoding='utf-8') as file:
            found = json.load(file)
    except (OSError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def _inside(value, least, most, usual):
    is_number = isinstance(value, (int, float)) and not isinstance(value, bool)
    return value if is_number and least <= value <= most else usual


class Look:
    """The letters: a description for Pango, the space between them, and their color."""

    def __init__(self, found=None):
        found = found if isinstance(found, dict) else {}
        family = found.get('family')
        # A comma would begin the name of a second font.
        good = isinstance(family, str) and 0 < len(family) <= 200 and ',' not in family and family.isprintable()
        self.family = family if good else FAMILY
        self.size = _inside(found.get('size'), 6, 48, SIZE)
        self.weight = int(_inside(found.get('weight'), 100, 900, 400))
        self.is_italic = found.get('italic') is True
        self.spacing = 1 + _inside(found.get('spacing'), 0, 20, 0) / 100
        color = found.get('color')
        self.color = color if isinstance(color, str) and re.fullmatch('#[0-9a-fA-F]{6}', color) else FRONT


class Words:
    """The texts of the shell in the language that was chosen. What has no translation stays English."""

    def __init__(self, language=None):
        good = isinstance(language, str) and re.fullmatch('[a-z-]{2,8}', language) and language != 'en'
        found = read_json(os.path.join(LANGUAGES, f'{language}.json')) if good else {}
        self.words = found.get('words') if isinstance(found.get('words'), dict) else {}
        self.is_turned = found.get('dir') == 'rtl'

    def __call__(self, text, *parts):
        found = self.words.get(text)
        # A text that counts has one form for each kind of number, and the last one always fits.
        if isinstance(found, dict):
            found = found.get('other')
        text = found if isinstance(found, str) else text
        for at, part in enumerate(parts, 1):
            text = text.replace(f'{{{at}}}' if f'{{{at}}}' in text else '{}', str(part), 1)
        return text
