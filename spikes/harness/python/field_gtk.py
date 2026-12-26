#!/usr/bin/env python3
"""Kibo Phase 0 test field app (GTK4): a single text entry that writes its state to a JSON file.

Used by S1/S2/S3 spikes to check which text arrives in a focused application window.
"""
import argparse
import json
import os
import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib  # noqa: E402


def atomic_write(path: str, data: dict) -> None:
    tmp = f"{path}.tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False)
        f.write("\n")
    os.replace(tmp, path)


class FieldApp(Gtk.Application):
    def __init__(self, out_path: str, title: str, initial: str):
        super().__init__(application_id=None, flags=0)
        self.out_path = out_path
        self.title = title
        self.initial = initial
        self.window = None
        self.entry = None
        self.active = False
        self.focus_events = 0
        self.activations = 0
        self.entry_focus_out = 0
        self.dump_pending = False

    def schedule_dump(self) -> None:
        # Coalesce bursts of "changed" signals (fast typing) into one dump so
        # the harness file writes do not throttle the application being tested.
        if self.dump_pending:
            return
        self.dump_pending = True
        GLib.idle_add(self.idle_dump)

    def idle_dump(self) -> bool:
        self.dump_pending = False
        self.dump()
        return False

    def dump(self) -> None:
        if self.entry is None:
            return
        text = self.entry.get_buffer().get_text()
        atomic_write(
            self.out_path,
            {
                "app": "gtk4",
                "title": self.title,
                "text": text,
                "cursor": self.entry.get_position(),
                "codepoints": [f"U+{ord(c):04X}" for c in text],
                "active": bool(self.active),
                "focus_cycles": self.focus_events,
                "activations": self.activations,
                "entry_focus_out": self.entry_focus_out,
                "pid": os.getpid(),
            },
        )

    def do_activate(self) -> None:
        self.window = Gtk.ApplicationWindow(application=self, title=self.title)
        self.window.set_default_size(520, 120)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        self.entry = Gtk.Entry()
        self.entry.set_text(self.initial)
        self.entry.set_hexpand(True)
        self.entry.connect("changed", lambda *_: self.schedule_dump())
        self.entry.connect("activate", self.on_activate)
        focus_ctrl = Gtk.EventControllerFocus()
        focus_ctrl.connect("leave", self.on_entry_leave)
        self.entry.add_controller(focus_ctrl)
        next_button = Gtk.Button(label="next")
        box.append(self.entry)
        box.append(next_button)
        self.window.set_child(box)
        self.window.connect("notify::is-active", self.on_active)
        self.window.connect("close-request", lambda *_: self.dump() or False)
        self.window.present()
        self.entry.grab_focus()
        self.dump()
        print(f"FIELD ready pid={os.getpid()}", flush=True)
        GLib.timeout_add(150, self.watch)

    def on_activate(self, *_args) -> None:
        # Fired by GTK when the Entry receives Enter/Return.
        self.activations += 1
        print(f"FIELD activate count={self.activations}", flush=True)
        self.dump()

    def on_entry_leave(self, *_args) -> None:
        # Fired when the Entry loses keyboard focus (for example after Tab).
        self.entry_focus_out += 1
        print(f"FIELD entry_focus_out count={self.entry_focus_out}", flush=True)
        self.dump()

    def on_active(self, *_args) -> None:
        self.active = bool(self.window.get_property("is-active"))
        if self.active:
            self.focus_events += 1
        print(f"FIELD active={str(self.active).lower()} cycles={self.focus_events}", flush=True)
        self.dump()

    def watch(self) -> bool:
        # Keep the JSON file fresh even if no signal fired.
        self.dump()
        return True


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--title", default="Kibo Field (GTK4)")
    ap.add_argument("--initial", default="")
    args = ap.parse_args()
    app = FieldApp(args.out, args.title, args.initial)
    return app.run([sys.argv[0]])


if __name__ == "__main__":
    raise SystemExit(main())
