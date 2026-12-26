#!/usr/bin/env python3
"""Minimal X11 CLIPBOARD owner for clipboard privacy tests.

Owns the CLIPBOARD selection, advertises TARGETS and serves UTF8_STRING.
With --hint the TARGETS list also contains the KDE x-kde-passwordManagerHint
atom, like a password manager does. Prints "OWNER ready" once it owns the
selection and exits when another client takes the selection.
"""
import argparse
import ctypes
import sys


class SelectionRequest(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int),
        ("serial", ctypes.c_ulong),
        ("send_event", ctypes.c_int),
        ("display", ctypes.c_void_p),
        ("owner", ctypes.c_ulong),
        ("requestor", ctypes.c_ulong),
        ("selection", ctypes.c_ulong),
        ("target", ctypes.c_ulong),
        ("property", ctypes.c_ulong),
        ("time", ctypes.c_ulong),
    ]


class SelectionEvent(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int),
        ("serial", ctypes.c_ulong),
        ("send_event", ctypes.c_int),
        ("display", ctypes.c_void_p),
        ("requestor", ctypes.c_ulong),
        ("selection", ctypes.c_ulong),
        ("target", ctypes.c_ulong),
        ("property", ctypes.c_ulong),
        ("time", ctypes.c_ulong),
    ]


class XEvent(ctypes.Union):
    _fields_ = [
        ("type", ctypes.c_int),
        ("xselectionrequest", SelectionRequest),
        ("xselection", SelectionEvent),
        ("pad", ctypes.c_long * 24),
    ]


def open_display():
    xlib = ctypes.CDLL("libX11.so.6")
    xlib.XOpenDisplay.restype = ctypes.c_void_p
    xlib.XOpenDisplay.argtypes = [ctypes.c_char_p]
    xlib.XDefaultRootWindow.restype = ctypes.c_ulong
    xlib.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
    xlib.XCreateSimpleWindow.restype = ctypes.c_ulong
    xlib.XCreateSimpleWindow.argtypes = [
        ctypes.c_void_p,
        ctypes.c_ulong,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_uint,
        ctypes.c_uint,
        ctypes.c_uint,
        ctypes.c_ulong,
        ctypes.c_ulong,
    ]
    xlib.XInternAtom.restype = ctypes.c_ulong
    xlib.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
    xlib.XSetSelectionOwner.argtypes = [
        ctypes.c_void_p,
        ctypes.c_ulong,
        ctypes.c_ulong,
        ctypes.c_ulong,
    ]
    xlib.XGetSelectionOwner.restype = ctypes.c_ulong
    xlib.XGetSelectionOwner.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
    xlib.XChangeProperty.argtypes = [
        ctypes.c_void_p,
        ctypes.c_ulong,
        ctypes.c_ulong,
        ctypes.c_ulong,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_void_p,
        ctypes.c_int,
    ]
    xlib.XSendEvent.argtypes = [
        ctypes.c_void_p,
        ctypes.c_ulong,
        ctypes.c_int,
        ctypes.c_long,
        ctypes.c_void_p,
    ]
    xlib.XNextEvent.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    xlib.XFlush.argtypes = [ctypes.c_void_p]
    xlib.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    return xlib


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--text", required=True)
    parser.add_argument("--hint", action="store_true")
    args = parser.parse_args()

    xlib = open_display()
    display = xlib.XOpenDisplay(None)
    if not display:
        print("cannot open X11 display", file=sys.stderr)
        return 1
    root = xlib.XDefaultRootWindow(display)
    window = xlib.XCreateSimpleWindow(display, root, 0, 0, 1, 1, 0, 0, 0)
    clipboard = xlib.XInternAtom(display, b"CLIPBOARD", 0)
    targets_atom = xlib.XInternAtom(display, b"TARGETS", 0)
    utf8 = xlib.XInternAtom(display, b"UTF8_STRING", 0)
    hint = xlib.XInternAtom(display, b"x-kde-passwordManagerHint", 0)
    atom_type = 4  # XA_ATOM
    xlib.XSetSelectionOwner(display, clipboard, window, 0)
    xlib.XSync(display, 0)
    if xlib.XGetSelectionOwner(display, clipboard) != window:
        print("cannot own CLIPBOARD", file=sys.stderr)
        return 1
    print("OWNER ready", flush=True)

    event = XEvent()
    while True:
        xlib.XNextEvent(display, ctypes.byref(event))
        if event.type == 30:  # SelectionRequest
            req = event.xselectionrequest
            prop = req.property if req.property else req.target
            if req.target == targets_atom:
                atoms = [targets_atom, utf8]
                if args.hint:
                    atoms.append(hint)
                data = (ctypes.c_ulong * len(atoms))(*atoms)
                xlib.XChangeProperty(
                    display, req.requestor, prop, atom_type, 32, 0, data, len(atoms)
                )
            elif req.target == utf8:
                raw = args.text.encode("utf-8")
                data = ctypes.create_string_buffer(raw)
                xlib.XChangeProperty(display, req.requestor, prop, utf8, 8, 0, data, len(raw))
            else:
                prop = 0
            reply = XEvent()
            reply.xselection.type = 31  # SelectionNotify
            reply.xselection.requestor = req.requestor
            reply.xselection.selection = req.selection
            reply.xselection.target = req.target
            reply.xselection.property = prop
            reply.xselection.time = req.time
            xlib.XSendEvent(display, req.requestor, 0, 0, ctypes.byref(reply))
            xlib.XFlush(display)
        elif event.type == 29:  # SelectionClear
            return 0


if __name__ == "__main__":
    sys.exit(main())
