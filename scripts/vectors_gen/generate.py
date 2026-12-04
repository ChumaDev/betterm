"""The entry logic: build the two generated files, write them, and format them with rustfmt."""

import subprocess
from pathlib import Path

from vectors_gen.crypto_file import crypto_text
from vectors_gen.vault_file import vault_text

CRYPTO_PATH = "crates/betterm-crypto/src/vectors.rs"
VAULT_PATH = "crates/betterm-vault/src/file/vectors.rs"


def main(repo: Path) -> None:
    (repo / CRYPTO_PATH).write_text(crypto_text(), encoding="utf-8")
    (repo / VAULT_PATH).write_text(vault_text(), encoding="utf-8")
    # rustfmt makes the output stable: the same input always gives the same bytes.
    for rel in [CRYPTO_PATH, VAULT_PATH]:
        subprocess.run(["rustfmt", "--edition", "2024", str(repo / rel)], check=True)
    print(f"wrote {CRYPTO_PATH} and {VAULT_PATH}")
