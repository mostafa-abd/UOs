"""One tab: the letters on the screen, and the shell or command behind them."""
import os
import re

from gi.repository import Gdk, Gio, GLib, Gtk, Pango, Vte

from .look import BACK, COLORS

LINES = 5000
# Letters, digits and what else an address has, without the point or bracket after it.
ADDRESS = r'https?://[^\s<>"\'`]+[^\s<>"\'`.,;:!?)\]}]'
PCRE2_CASELESS, PCRE2_MULTILINE = 0x8, 0x400


def color(text):
    found = Gdk.RGBA()
    found.parse(text)
    return found


class Tab(Gtk.Box):
    def __init__(self, window, folder, command, environment):
        super().__init__()
        self.window, self.number, self.folder = window, None, folder
        # A command stands in the place of the shell, so it counts as running from its beginning.
        self.is_shell = not command
        self.terminal = terminal = Vte.Terminal()
        # Lines go from left to right also in Arabic. Their words turn by themselves.
        terminal.set_direction(Gtk.TextDirection.LTR)
        terminal.set_scrollback_lines(LINES)
        terminal.set_audible_bell(False)
        terminal.set_mouse_autohide(True)
        terminal.set_cursor_blink_mode(Vte.CursorBlinkMode.OFF)
        terminal.set_allow_hyperlink(True)
        terminal.set_size(88, 26)
        self.links = terminal.match_add_regex(Vte.Regex.new_for_match(ADDRESS, -1, PCRE2_CASELESS | PCRE2_MULTILINE), 0)
        terminal.match_set_cursor_name(self.links, 'pointer')
        self.dress()
        terminal.connect('child-exited', lambda *_: window.drop(self))
        terminal.connect('window-title-changed', lambda *_: window.renamed(self))
        terminal.connect('button-press-event', self.pressed)
        terminal.connect('popup-menu', lambda *_: window.show_menu(self) or True)
        # In a view that scrolls by itself the window would not open with the size from above.
        self.pack_start(terminal, True, True, 0)
        self.pack_start(Gtk.Scrollbar(orientation=Gtk.Orientation.VERTICAL, adjustment=terminal.get_vadjustment()), False, False, 0)
        self.show_all()
        self.begin(command or [Vte.get_user_shell() or '/bin/bash'], environment)

    def dress(self):
        look = self.window.app.look
        font = Pango.FontDescription()
        font.set_family(look.family)
        font.set_size(round(look.size * Pango.SCALE))
        font.set_weight(look.weight)
        font.set_style(Pango.Style.ITALIC if look.is_italic else Pango.Style.NORMAL)
        self.terminal.set_font(font)
        self.terminal.set_cell_width_scale(look.spacing)
        self.terminal.set_colors(color(look.color), color(BACK), [color(one) for one in COLORS])

    # ---------- The program ----------

    def begin(self, command, environment):
        folder = self.folder if self.folder and os.path.isdir(self.folder) else GLib.get_home_dir()
        flags = GLib.SpawnFlags.SEARCH_PATH_FROM_ENVP
        self.terminal.spawn_async(Vte.PtyFlags.DEFAULT, folder, command, environment, flags, None, None, -1, None, self.began)

    def began(self, terminal, number, error):
        if error:
            terminal.feed(f'{error.message}\r\n'.encode())
        else:
            self.number = number

    def place(self):
        """The folder that the shell is in now."""
        try:
            self.folder = os.readlink(f'/proc/{self.number}/cwd')
        except OSError:
            pass
        return self.folder

    def running(self):
        """The name of the program that runs in it, or None while the shell waits for a command."""
        pty = self.terminal.get_pty()
        if not self.number or not pty:
            return None
        try:
            front = os.tcgetpgrp(pty.get_fd())
        except OSError:
            return None
        if front in (0, -1) or (front == self.number and self.is_shell):
            return None
        try:
            with open(f'/proc/{front}/comm', encoding='utf-8', errors='replace') as file:
                return file.read().strip()
        except OSError:
            return None

    def name(self):
        """The title without the names of the person and the computer, which every tab has."""
        title = re.sub(r'^[^@\s:]+@[^\s:]+:\s*', '', self.terminal.get_window_title() or '').strip()
        # Not every shell gives a title.
        return title or os.path.basename(self.folder or '') or self.window.say('Terminal')

    # ---------- The mouse ----------

    def address_at(self, event):
        found = self.terminal.hyperlink_check_event(event) or self.terminal.match_check_event(event)[0]
        return found if found and re.match('https?://', found) else None

    def pressed(self, _, event):
        if event.triggers_context_menu():
            self.window.show_menu(self, event, self.address_at(event))
            return True
        address = event.button == 1 and event.state & Gdk.ModifierType.CONTROL_MASK and self.address_at(event)
        if address:
            open_address(address)
            return True
        return False


def open_address(address):
    try:
        Gio.Subprocess.new(['xdg-open', address], Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE)
    except GLib.Error as error:
        print(f'The address did not open: {error.message}')
