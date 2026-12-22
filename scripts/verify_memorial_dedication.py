#!/usr/bin/env python3
"""Fail closed on changes to the byte-exact public memorial README suffix."""

import hashlib
from pathlib import Path
import sys


MARKER = b"## In Loving Memory of Ashlan Haley Rapponotti"
EXPECTED = "8b08fab48d624cf645e50f0b0608131b971b5297913e2a86d2bc3fb3aaf83869"


def verify(path: Path) -> None:
    readme = path.read_bytes()
    if readme.count(MARKER) != 1:
        raise ValueError("README must contain exactly one memorial dedication marker")
    memorial = readme[readme.index(MARKER):]
    if hashlib.sha256(memorial).hexdigest() != EXPECTED:
        raise ValueError("README memorial dedication changed; keep its bytes unchanged")


if __name__ == "__main__":
    try:
        verify(Path(__file__).resolve().parent.parent / "README.md")
    except (OSError, ValueError) as error:
        sys.exit(f"Memorial preservation check failed: {error}")
    print("PASS: README memorial dedication is byte-exact.")
