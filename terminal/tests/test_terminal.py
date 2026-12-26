"""The parts of the Terminal app that need no display: python3 -m unittest discover -s terminal/tests -t ."""
import json
import os
import tempfile
import unittest
from unittest import mock

from terminal import kept, look
from terminal.command import read_words


class Settings(unittest.TestCase):
    def test_what_was_chosen(self):
        found = look.Look({'family': 'DejaVu Sans Mono', 'size': 14, 'weight': 700, 'italic': True, 'spacing': 10, 'color': '#00ff00'})
        self.assertEqual((found.family, found.size, found.weight, found.is_italic, found.color), ('DejaVu Sans Mono', 14, 700, True, '#00ff00'))
        self.assertAlmostEqual(found.spacing, 1.1)

    def test_what_cannot_be_right_is_as_usual(self):
        for bad in (None, [], {'family': 'a,b', 'size': 900, 'weight': 'x', 'spacing': True, 'color': 'red'}):
            found = look.Look(bad)
            self.assertEqual((found.family, found.size, found.weight, found.spacing, found.color), (look.FAMILY, look.SIZE, 400, 1, look.FRONT))

    def test_words(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(look, 'LANGUAGES', folder):
            words = {'Close': 'إغلاق', '“{}” is still running and will then end.': 'لا يزال “{}” يعمل', '{} programs': {'two': 'اثنان', 'other': '{} برامج'}}
            with open(f'{folder}/ar.json', 'w', encoding='utf-8') as file:
                json.dump({'dir': 'rtl', 'words': words}, file)
            say = look.Words('ar')
            self.assertTrue(say.is_turned)
            self.assertEqual(say('Close'), 'إغلاق')
            self.assertEqual(say('“{}” is still running and will then end.', 'vim'), 'لا يزال “vim” يعمل')
            self.assertEqual(say('{} programs', 3), '3 برامج')
            self.assertEqual(say('New Tab'), 'New Tab')
        for other in (None, 'en', '../ar', 'de'):
            self.assertFalse(look.Words(other).is_turned)
            self.assertEqual(look.Words(other)('“{}” is still running and will then end.', '{}'), '“{}” is still running and will then end.')


class Command(unittest.TestCase):
    def test_what_is_opened(self):
        self.assertEqual(read_words([]), (False, None, []))
        self.assertEqual(read_words(['--again']), (True, None, []))
        self.assertEqual(read_words(['--folder=/home/a b']), (False, '/home/a b', []))
        self.assertEqual(read_words(['--working-directory=/tmp', '--', 'top', '--again']), (False, '/tmp', ['top', '--again']))
        self.assertEqual(read_words(['-e', 'nano', 'x']), (False, None, ['nano', 'x']))
        self.assertEqual(read_words(['nano', 'x']), (False, None, ['nano', 'x']))


class Tabs(unittest.TestCase):
    def test_folders_with_a_password_stay_out(self):
        line = '90 30 0:52 / /home/a/My\\040Vault rw,nosuid - fuse.gocryptfs /home/a/.x rw\n31 1 0:26 / /home rw - btrfs /dev/sda2 rw\n'
        self.assertEqual(kept.locked_places(line), ['/home/a/My Vault'])
        locked = ['/home/a/My Vault']
        self.assertFalse(kept.can_keep('/home/a/My Vault', locked) or kept.can_keep('/home/a/My Vault/b', locked))
        self.assertTrue(kept.can_keep('/home/a/My Vault 2', locked))

    def test_there_and_back(self):
        with tempfile.TemporaryDirectory() as home:
            folders = [os.path.join(home, name) for name in ('a', 'b', 'c')]
            for folder in folders:
                os.mkdir(folder)
            kept.write(home, [(folders, 2), (folders[:1], 0)])
            self.assertEqual(os.stat(os.path.join(home, kept.FILE)).st_mode & 0o777, 0o600)
            os.rmdir(folders[0])
            # The one in front stays in front, and a window without any folder does not come back.
            self.assertEqual(kept.read(home), [(folders[1:], 1)])
            kept.forget(home)
            kept.forget(home)
            self.assertEqual(kept.read(home), [])

    def test_a_vault_in_front(self):
        self.assertEqual(kept.pack([(['/v', '/a', None], 0)], ['/v']), {'windows': [{'tabs': ['/a'], 'at': 0}]})

    def test_damaged_files(self):
        for bad in ({}, {'windows': 3}, {'windows': [3, {'tabs': 'x'}, {'tabs': [4, '/gone/for/good']}]}):
            self.assertEqual(kept.unpack(bad), [])


if __name__ == '__main__':
    unittest.main()
