"""Generator for the Betterm known-answer vectors (ARCHITECTURE section 11, M1).

The modules, by responsibility:

    inputs.py       the fixed, non-secret inputs and the parameters the vectors are generated with
    primitives.py   the reference primitives (HKDF-SHA256, HMAC-SHA256 and Argon2id) from the `cryptography` package
    layout.py       the encoding helpers, the header layout message, and the AAD of the slots and the records
    rust_consts.py  the emitters that format bytes and plain strings as Rust constants
    crypto_file.py  the text of crates/betterm-crypto/src/vectors.rs
    vault_file.py   the text of crates/betterm-vault/src/file/vectors.rs
    generate.py     the entry logic: write both files, then format them with rustfmt

The reference is independent of the Rust code, which only calls the same primitives through the vetted crates
(CLAUDE.md rule 1). The layouts of the AAD inputs and the header message are written from the format description
(ARCHITECTURE sections 6 and 7 and the module docs of `betterm-vault`'s file layout), not copied from the Rust encoder.

The entry point is scripts/gen-betterm-vectors.py.
"""
