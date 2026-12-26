#!/usr/bin/env python3
"""Kibo Phase 0 test field app (Qt5): a QLineEdit that writes its state to a JSON file.

Matches field_gtk.py output so the same spike checks can assert against either toolkit.
"""
import argparse
import json
import os
import sys

from PyQt5.QtCore import QTimer, Qt
from PyQt5.QtWidgets import QApplication, QLineEdit, QWidget


def atomic_write(path: str, data: dict) -> None:
    tmp = f"{path}.tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False)
        f.write("\n")
    os.replace(tmp, path)


class Field(QWidget):
    def __init__(self, out_path: str, title: str, initial: str):
        super().__init__()
        self.out_path = out_path
        self.title = title
        self.active = False
        self.focus_cycles = 0
        self.setWindowTitle(title)
        self.resize(520, 120)
        self.edit = QLineEdit(self)
        self.edit.setGeometry(10, 40, 500, 36)
        self.edit.setText(initial)
        self.edit.textChanged.connect(lambda *_: self.dump())
        self.setAttribute(Qt.WA_InputMethodEnabled, True)

    def dump(self) -> None:
        text = self.edit.text()
        atomic_write(
            self.out_path,
            {
                "app": "qt5",
                "title": self.title,
                "text": text,
                "codepoints": [f"U+{ord(c):04X}" for c in text],
                "active": bool(self.active),
                "focus_cycles": self.focus_cycles,
                "pid": os.getpid(),
            },
        )

    def changeEvent(self, event):
        super().changeEvent(event)
        if event.type() == event.ActivationChange:
            active = self.isActiveWindow()
            if active and not self.active:
                self.focus_cycles += 1
            self.active = active
            print(f"FIELD active={str(active).lower()} cycles={self.focus_cycles}", flush=True)
            self.dump()

    def showEvent(self, event):
        super().showEvent(event)
        self.edit.setFocus()
        QTimer.singleShot(100, self.edit.setFocus)
        self.dump()
        print(f"FIELD ready pid={os.getpid()}", flush=True)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--title", default="Kibo Field (Qt5)")
    ap.add_argument("--initial", default="")
    args = ap.parse_args()
    app = QApplication([sys.argv[0]])
    w = Field(args.out, args.title, args.initial)
    w.show()
    w.raise_()
    w.activateWindow()
    return app.exec_()


if __name__ == "__main__":
    raise SystemExit(main())
