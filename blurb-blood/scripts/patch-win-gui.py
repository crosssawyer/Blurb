#!/usr/bin/env python3
"""Patch a PE32+ (Windows x64) executable from CUI (3) to WINDOWS_GUI (2)
so double-clicking Blurb.exe launches cleanly with zero Command Prompt window."""
import struct
import sys


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: patch-win-gui.py <path-to-Blurb.exe>")
    path = sys.argv[1]
    with open(path, "rb") as f:
        data = bytearray(f.read())
    if data[:2] != b"MZ":
        raise SystemExit(f"{path}: missing MZ DOS header")
    pe_off = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe_off : pe_off + 4] != b"PE\x00\x00":
        raise SystemExit(f"{path}: missing PE signature")
    opt_off = pe_off + 24
    magic = struct.unpack_from("<H", data, opt_off)[0]
    if magic != 0x20B:
        raise SystemExit(f"{path}: expected PE32+ (0x20B), got {hex(magic)}")
    sub_off = opt_off + 68
    old_sub = struct.unpack_from("<H", data, sub_off)[0]
    struct.pack_into("<H", data, sub_off, 2)       # IMAGE_SUBSYSTEM_WINDOWS_GUI
    struct.pack_into("<I", data, opt_off + 64, 0)  # clear optional PE checksum
    with open(path, "wb") as f:
        f.write(data)
    print(f"Patched {path}: PE Subsystem {old_sub} -> 2 (WINDOWS_GUI)")


if __name__ == "__main__":
    main()
