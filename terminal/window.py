"""One window with its tabs."""
from gi.repository import Gdk, Gio, GLib, Gtk, Pango, Vte

from .tab import PCRE2_CASELESS, PCRE2_MULTILINE, Tab, open_address

CONTROL, SHIFT, ALT, SUPER = (
    Gdk.ModifierType.CONTROL_MASK,
    Gdk.ModifierType.SHIFT_MASK,
    Gdk.ModifierType.MOD1_MASK,
    Gdk.ModifierType.SUPER_MASK,
)
HELD = CONTROL | SHIFT | ALT | SUPER
KEYS = {
    (CONTROL | SHIFT, 't'): 'new_tab',
    (SUPER, 't'): 'new_tab',
    (CONTROL | SHIFT, 'w'): 'close_tab',
    (SUPER, 'w'): 'close_tab',
    (CONTROL | SHIFT, 'n'): 'new_window',
    (CONTROL | SHIFT, 'c'): 'copy',
    (CONTROL | SHIFT, 'v'): 'paste',
    (CONTROL | SHIFT, 'f'): 'find',
    (CONTROL | SHIFT, 'r'): 'find',
    (CONTROL, 'Tab'): 'next',
    (CONTROL | SHIFT, 'Tab'): 'previous',
    (CONTROL, 'Page_Down'): 'next',
    (CONTROL, 'Page_Up'): 'previous',
    (CONTROL | SHIFT, 'Page_Down'): 'move_on',
    (CONTROL | SHIFT, 'Page_Up'): 'move_back',
    (CONTROL, 'plus'): 'larger',
    (CONTROL, 'equal'): 'larger',
    (CONTROL, 'minus'): 'smaller',
    (CONTROL, '0'): 'usual_size',
    (0, 'F11'): 'full',
}
SAME = {'ISO_Left_Tab': 'Tab', 'KP_Add': 'plus', 'KP_Subtract': 'minus', 'KP_0': '0', 'KP_Page_Up': 'Page_Up', 'KP_Page_Down': 'Page_Down'}
ZOOM = 1.1


def key_name(event):
    """The key as its Latin letter, so ⇧⌃T also works while an Arabic keyboard is chosen."""
    name = Gdk.keyval_name(Gdk.keyval_to_lower(event.keyval)) or ''
    if len(name) == 1 and name.isascii() or name in SAME or len(name) > 1 and event.keyval > 0xFF00 and event.keyval < 0x10000:
        return SAME.get(name, name)
    found, keys, values = Gdk.Keymap.get_for_display(Gdk.Display.get_default()).get_entries_for_keycode(event.hardware_keycode)
    for key, value in zip(keys, values) if found else ():
        name = Gdk.keyval_name(value) or ''
        if key.level == 0 and len(name) == 1 and name.isascii():
            return name
    return SAME.get(name, name)


class Window(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app, title=app.say('Terminal'))
        self.app, self.zoom, self.is_full, self.may_close = app, 1, False, False
        self.say = app.say
        self.book = book = Gtk.Notebook(scrollable=True, show_border=False, show_tabs=False, can_focus=False)
        add = Gtk.Button.new_from_icon_name('list-add-symbolic', Gtk.IconSize.MENU)
        add.set_tooltip_text(self.say('New Tab'))
        add.set_focus_on_click(False)
        add.connect('clicked', lambda _: self.new_tab())
        add.show()
        book.set_action_widget(add, Gtk.PackType.END)
        book.connect('switch-page', lambda _, tab, __: self.shown(tab))
        book.connect('page-reordered', lambda *_: app.changed())
        self.bar = self.make_find_bar()
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        box.pack_start(self.bar, False, False, 0)
        box.pack_start(book, True, True, 0)
        self.add(box)
        box.show()
        book.show()
        self.connect('key-press-event', self.key)
        self.connect('delete-event', self.leaves)
        self.connect('window-state-event', self.state_changed)

    def tabs(self):
        return [self.book.get_nth_page(at) for at in range(self.book.get_n_pages())]

    @property
    def tab(self):
        return self.book.get_nth_page(self.book.get_current_page())

    # ---------- Tabs ----------

    def new_tab(self, folder=None, command=None, environment=None):
        now = self.tab
        tab = Tab(self, folder or (now.place() if now else None), command, environment)
        tab.environment = environment or (now.environment if now else None)
        at = self.book.insert_page(tab, self.make_label(tab), self.book.get_current_page() + 1)
        self.book.set_tab_reorderable(tab, True)
        self.book.child_set_property(tab, 'tab-expand', True)
        self.book.set_show_tabs(self.book.get_n_pages() > 1)
        tab.terminal.set_font_scale(self.zoom)
        self.book.set_current_page(at)
        tab.terminal.grab_focus()
        self.app.changed()
        return tab

    def make_label(self, tab):
        tab.label = Gtk.Label(label=tab.name(), ellipsize=Pango.EllipsizeMode.END, hexpand=True, width_chars=1)
        close = Gtk.Button.new_from_icon_name('window-close-symbolic', Gtk.IconSize.MENU)
        close.set_tooltip_text(self.say('Close Tab'))
        close.set_focus_on_click(False)
        close.connect('clicked', lambda _: self.close_tab(tab))
        box = Gtk.Box()
        box.pack_start(close, False, False, 0)
        box.pack_start(tab.label, True, True, 0)
        around = Gtk.EventBox(visible_window=False)
        around.add(box)
        around.connect('button-press-event', self.label_pressed, tab)
        around.show_all()
        return around

    def label_pressed(self, _, event, tab):
        if event.button == 2:
            self.close_tab(tab)
            return True
        if event.triggers_context_menu():
            others = [one for one in self.tabs() if one is not tab]
            rows = [('New Tab', self.new_tab), ('Close Tab', lambda: self.close_tab(tab))]
            self.pop_up([*rows, ('Close Other Tabs', lambda: self.ask_close(others, lambda: [self.end(one) for one in others]))], event)
            return True
        return False

    def renamed(self, tab):
        if not hasattr(tab, 'label'):
            return
        tab.label.set_text(tab.name())
        tab.label.set_tooltip_text(tab.name())
        if tab is self.tab:
            self.set_title(tab.name())
        self.app.changed()

    def shown(self, tab):
        self.set_title(tab.name())
        self.bar.set_search_mode(False)
        tab.terminal.grab_focus()
        self.app.changed()

    def step(self, by):
        self.book.set_current_page((self.book.get_current_page() + by) % self.book.get_n_pages())

    def move(self, by):
        self.book.reorder_child(self.tab, (self.book.get_current_page() + by) % self.book.get_n_pages())

    # ---------- Closing ----------

    def ask_close(self, tabs, then, is_window=False):
        """Runs `then` at once, or after a question when a program still runs in one of the tabs."""
        names = [name for name in (tab.running() for tab in tabs) if name]
        if not names:
            return then()
        if len(names) == 1:
            about = self.say('“{}” is still running and will then end.', names[0])
        else:
            about = self.say('{} programs are still running and will then end.', len(names))
        title = 'Close this window?' if is_window else 'Close this tab?' if len(tabs) == 1 else 'Close these tabs?'
        box = Gtk.MessageDialog(transient_for=self, modal=True, message_type=Gtk.MessageType.QUESTION, text=self.say(title), secondary_text=about)
        box.add_button(self.say('Cancel'), Gtk.ResponseType.CANCEL)
        box.add_button(self.say('Close'), Gtk.ResponseType.OK).get_style_context().add_class('destructive-action')
        box.set_default_response(Gtk.ResponseType.CANCEL)
        # Otherwise the text has the keyboard first.
        box.get_widget_for_response(Gtk.ResponseType.CANCEL).grab_focus()

        def answered(_, answer):
            box.destroy()
            if answer == Gtk.ResponseType.OK:
                then()

        box.connect('response', answered)
        box.present()

    def close_tab(self, tab=None):
        tab = tab or self.tab
        self.ask_close([tab], lambda: self.end(tab))

    def end(self, tab):
        """Without its terminal the programs of a tab get the sign that it is gone."""
        if tab in self.tabs():
            self.drop(tab)

    def drop(self, tab):
        at = self.book.page_num(tab)
        if at < 0:
            return
        if self.book.get_n_pages() == 1:
            self.may_close = True
            self.destroy()
            return
        self.book.remove_page(at)
        tab.destroy()
        self.book.set_show_tabs(self.book.get_n_pages() > 1)
        self.tab.terminal.grab_focus()
        self.app.changed()

    def leaves(self, *_):
        if self.may_close:
            return False

        def go():
            self.may_close = True
            self.destroy()

        self.ask_close(self.tabs(), go, True)
        return True

    # ---------- Keys and menus ----------

    def key(self, _, event):
        held, name = event.state & HELD, key_name(event)
        what = KEYS.get((held, name)) or KEYS.get((held & ~SHIFT, name) if name in ('plus', '0') else None)
        if what:
            getattr(self, what)()
            return True
        if held == ALT and name in '123456789' and len(name) == 1 and self.book.get_n_pages() > 1:
            at = int(name) - 1
            # The last digit is the last tab, as in browsers.
            self.book.set_current_page(self.book.get_n_pages() - 1 if name == '9' else at)
            return True
        # Keys such as Tab belong to the terminal, and not to the buttons around it.
        return self.tab.terminal.has_focus() and self.tab.terminal.event(event)

    def new_window(self):
        self.app.open_window(self.tab.place(), environment=self.tab.environment)

    def copy(self):
        if self.tab.terminal.get_has_selection():
            self.tab.terminal.copy_clipboard_format(Vte.Format.TEXT)

    def paste(self):
        self.tab.terminal.paste_clipboard()

    def next(self):
        self.step(1)

    def previous(self):
        self.step(-1)

    def move_on(self):
        self.move(1)

    def move_back(self):
        self.move(-1)

    def scale(self, zoom):
        self.zoom = min(4, max(0.4, zoom))
        for tab in self.tabs():
            tab.terminal.set_font_scale(self.zoom)

    def larger(self):
        self.scale(self.zoom * ZOOM)

    def smaller(self):
        self.scale(self.zoom / ZOOM)

    def usual_size(self):
        self.scale(1)

    def full(self):
        self.unfullscreen() if self.is_full else self.fullscreen()

    def state_changed(self, _, event):
        self.is_full = bool(event.new_window_state & Gdk.WindowState.FULLSCREEN)

    def pop_up(self, rows, event):
        menu = Gtk.Menu()
        for row in rows:
            if row is None:
                menu.append(Gtk.SeparatorMenuItem())
                continue
            text, act, *can = row
            entry = Gtk.MenuItem(label=self.say(text), sensitive=not can or bool(can[0]))
            entry.connect('activate', lambda _, act=act: act())
            menu.append(entry)
        menu.attach_to_widget(self.book)
        # Its rows still have to run after it is hidden.
        menu.connect('deactivate', lambda _: GLib.idle_add(menu.destroy))
        menu.show_all()
        if event:
            menu.popup_at_pointer(event)
        else:
            menu.popup_at_widget(self.tab, Gdk.Gravity.CENTER, Gdk.Gravity.CENTER, None)

    def show_menu(self, tab, event=None, address=None):
        rows = [('Open Link', lambda: open_address(address)), None] if address else []
        rows += [('Copy', self.copy, tab.terminal.get_has_selection()), ('Paste', self.paste), ('Select All', tab.terminal.select_all)]
        rows += [None, ('Find…', self.find), None, ('New Tab', self.new_tab), ('New Window', self.new_window), ('Close Tab', self.close_tab)]
        self.pop_up(rows, event)

    # ---------- Finding ----------

    def make_find_bar(self):
        bar = Gtk.SearchBar()
        self.field = Gtk.SearchEntry(placeholder_text=self.say('Find'), width_chars=30)
        bar.add(self.field)
        bar.connect_entry(self.field)
        self.field.connect('search-changed', self.look_for)
        self.field.connect('activate', lambda _: self.tab.terminal.search_find_previous())
        self.field.connect('previous-match', lambda _: self.tab.terminal.search_find_previous())
        self.field.connect('next-match', lambda _: self.tab.terminal.search_find_next())
        bar.connect('notify::search-mode-enabled', lambda *_: bar.get_search_mode() or self.tab and self.tab.terminal.grab_focus())
        bar.show_all()
        return bar

    def find(self):
        self.bar.set_search_mode(True)
        self.field.grab_focus()

    def look_for(self, field):
        terminal, text = self.tab.terminal, field.get_text()
        escaped = GLib.Regex.escape_string(text, -1)
        terminal.search_set_regex(Vte.Regex.new_for_search(escaped, -1, PCRE2_CASELESS | PCRE2_MULTILINE) if text else None, 0)
        terminal.search_set_wrap_around(True)
        if text:
            terminal.search_find_previous()
        else:
            terminal.unselect_all()
