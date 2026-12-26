#!/usr/bin/env python3
"""Kibo Phase 0 S7 test form: a normal entry, a password entry and a button.

Focus moves are driven by timers and logged with MARK lines so the spike log
correlates AT-SPI events with the widget that received focus.
"""
import sys
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk  # noqa: E402


class FormWindow(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app, title="Kibo AT-SPI test form")
        self.set_default_size(420, 220)

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        box.set_margin_top(16)
        box.set_margin_bottom(16)
        box.set_margin_start(16)
        box.set_margin_end(16)

        self.entry = Gtk.Entry()
        self.entry.set_placeholder_text("Normal entry")
        self.entry.update_property([Gtk.AccessibleProperty.LABEL], ["Normal entry"])
        box.append(Gtk.Label(label="Normal entry"))
        box.append(self.entry)

        self.password = Gtk.PasswordEntry()
        self.password.set_show_peek_icon(False)
        self.password.update_property([Gtk.AccessibleProperty.LABEL], ["Password entry"])
        box.append(Gtk.Label(label="Password entry"))
        box.append(self.password)

        self.button = Gtk.Button(label="Plain button")
        box.append(self.button)

        self.set_child(box)

    def mark(self, text):
        print(f"MARK {text}", flush=True)


class FormApp(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="io.github.alahu.KiboSpikeAtspiForm")

    def do_activate(self):
        self.win = FormWindow(self)
        self.win.present()
        self.win.mark("window presented")
        GLib.timeout_add(600, self.focus_entry)
        GLib.timeout_add(1700, self.focus_password)
        GLib.timeout_add(2800, self.focus_button)
        GLib.timeout_add(3700, self.finish)

    def focus_entry(self):
        self.win.mark("focus normal")
        self.win.entry.grab_focus()
        return False

    def focus_password(self):
        self.win.mark("focus password")
        self.win.password.grab_focus()
        return False

    def focus_button(self):
        self.win.mark("focus button")
        self.win.button.grab_focus()
        return False

    def finish(self):
        self.win.mark("quit")
        self.quit()
        return False


if __name__ == "__main__":
    sys.exit(FormApp().run(sys.argv))
