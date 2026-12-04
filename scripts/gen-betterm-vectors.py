#!/usr/bin/env python3
"""Generates the Betterm known-answer vectors (ARCHITECTURE section 11, M1).

The logic lives in the scripts/vectors_gen package (see its __init__.py). Edit it there, then run this script. Do not
edit the two generated files by hand: crates/betterm-crypto/src/vectors.rs and crates/betterm-vault/src/file/vectors.rs.

Run it with a Python that has the `cryptography` package installed:

    python3 -I scripts/gen-betterm-vectors.py

Running it again with the same library version leaves the files unchanged.
"""

import sys
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
# `-I` keeps the script's directory off sys.path, so add it here. Bytecode stays out of scripts/.
sys.path.insert(0, str(SCRIPTS))
sys.dont_write_bytecode = True

from vectors_gen.generate import main  # noqa: E402

if __name__ == "__main__":
    main(SCRIPTS.parent)
