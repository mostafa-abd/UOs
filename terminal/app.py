"""One program for all windows of the terminal. A second start only tells the first one what to open."""
import os

import gi

gi.require_version('Gtk', '3.0')
gi.require_version('Gdk', '3.0')
gi.require_version('Vte', '2.91')
from gi.repository import Gdk, Gio, GLib, Gtk  # noqa: E402

from . import kept  # noqa: E402
from .command import read_words  # noqa: E402
from .look import SETTINGS, Look, Words, read_json  # noqa: E402
from .window import Window  # noqa: E402

NAME = 'universal-os-terminal'
STYLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'style.css')
# A shutdown closes the apps faster, so the tabs from before it are the ones that are kept.
SETTLE = 6


class Terminal(Gtk.Application):
    def __init__(self):
        flags = Gio.ApplicationFlags.HANDLES_COMMAND_LINE | Gio.ApplicationFlags.SEND_ENVIRONMENT
        super().__init__(application_id='io.github.universal_os.Terminal', flags=flags)
        self.home, self.timer = GLib.get_home_dir(), 0
        self.read_settings()

    def do_startup(self):
        Gtk.Application.do_startup(self)
        Gtk.Settings.get_default().set_property('gtk-application-prefer-dark-theme', True)
        style = Gtk.CssProvider()
        style.load_from_path(STYLE)
        Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), style, Gtk.STYLE_PROVIDER_PRIORITY_USER + 1)
        self.watch = Gio.File.new_for_path(os.path.join(self.home, SETTINGS)).monitor_file(Gio.FileMonitorFlags.WATCH_MOVES, None)
        self.watch.connect('changed', self.settings_changed)

    def read_settings(self):
        found = read_json(os.path.join(self.home, SETTINGS))
        self.look, self.say = Look(found.get('look')), Words(found.get('language'))
        self.keeps = found.get('again') is True
        Gtk.Widget.set_default_direction(Gtk.TextDirection.RTL if self.say.is_turned else Gtk.TextDirection.LTR)

    def settings_changed(self, *_):
        self.read_settings()
        for window in self.get_windows():
            if isinstance(window, Window):
                window.say = self.say
                for tab in window.tabs():
                    tab.dress()
        self.changed()

    def do_command_line(self, line):
        again, folder, command = read_words(line.get_arguments()[1:])
        environment = line.get_environ()
        folder = os.path.join(line.get_cwd() or self.home, folder) if folder else line.get_cwd()
        before = kept.read(self.home) if again and not self.get_windows() else []
        for folders, front in before:
            window = self.open_window(folders[0], environment=environment)
            for one in folders[1:]:
                window.new_tab(one, environment=environment)
            window.book.set_current_page(front)
        if not before:
            self.open_window(folder, command, environment)
        return 0

    def open_window(self, folder=None, command=None, environment=None):
        window = Window(self)
        window.new_tab(folder, command, environment)
        window.present()
        return window

    def changed(self):
        """The folders are written a while after the last change, and nothing runs until the next one."""
        if self.timer:
            GLib.source_remove(self.timer)
        self.timer = GLib.timeout_add_seconds(SETTLE, self.keep)

    def keep(self):
        self.timer = 0
        try:
            if self.keeps:
                windows = [window for window in reversed(self.get_windows()) if isinstance(window, Window)]
                kept.write(self.home, [([tab.place() for tab in window.tabs()], window.book.get_current_page()) for window in windows])
            else:
                kept.forget(self.home)
        except OSError as error:
            print(f'The tabs were not kept: {error}')
        return False


def run(words):
    # The compositor knows the windows by this name, and draws their frames.
    GLib.set_prgname(NAME)
    return Terminal().run(words)
