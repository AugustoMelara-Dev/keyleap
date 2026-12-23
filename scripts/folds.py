#!/usr/bin/env python3
"""Writes crates/core/src/folds.rs: letters with marks, and what they are without.

    python3 scripts/folds.py > crates/core/src/folds.rs && cargo fmt
"""
import sys
import unicodedata as u

# Letters that Unicode does not take apart, but people type without the stroke.
EXTRA = {"æ": "ae", "œ": "oe", "ø": "o", "đ": "d", "ð": "d", "ħ": "h", "ı": "i", "ł": "l", "ŧ": "t", "ß": "ss", "ς": "σ"}
KANA = range(0x3040, 0x3100)


def bare(c):
    parts = u.normalize("NFD", c)
    return "".join(p for p in parts if not u.combining(p))


pairs = dict(EXTRA)
for code in range(0x80, 0x10000):
    c = chr(code)
    if u.combining(c) or c != c.lower() or code in KANA or 0xAC00 <= code < 0xD7A4 or 0xF900 <= code < 0xFB00:
        continue
    b = bare(c)
    if b and b != c and len(b) == 1:
        pairs[c] = pairs.get(b, b)

groups = {}
for c, b in pairs.items():
    groups.setdefault(b, []).append(c)
marks, start = [], None
for code in range(0x300, 0x2100):
    # Not the ones that Indian and other scripts write their vowels with.
    on = u.combining(chr(code)) != 0 and (code < 0x700 or 0x1AB0 <= code < 0x1B00 or code >= 0x1DC0)
    if on and start is None:
        start = code
    if not on and start is not None:
        marks.append((start, code - 1))
        start = None

out = sys.stdout
out.write("//! Written by `scripts/folds.py` from Unicode %s. Do not edit.\n\n" % u.unidata_version)
out.write("/// A letter without marks, and all that become it.\npub const LETTERS: &[(&str, &str)] = &[\n")
for b in sorted(groups):
    out.write('    ("%s", "%s"),\n' % (b, "".join(sorted(groups[b]))))
out.write("];\n\n/// Marks that go on top of the letter before them.\npub const MARKS: &[(u32, u32)] = &[\n")
for a, b in marks:
    out.write("    (0x%X, 0x%X),\n" % (a, b))
out.write("];\n")
