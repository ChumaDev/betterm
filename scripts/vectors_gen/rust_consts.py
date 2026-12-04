"""Emitters that format bytes and plain strings as Rust constants, for the generated vectors files."""


def rust_bytes(name: str, data: bytes, comment: str, kind: str = "array") -> str:
    """Formats bytes as a Rust constant. `kind` is `array` for a fixed length, or `slice` for a Vec-sized one."""
    items = [f"0x{b:02x}" for b in data]
    lines = []
    for start in range(0, len(items), 12):
        lines.append("    " + ", ".join(items[start : start + 12]) + ",")
    body = "\n".join(lines)
    if kind == "array":
        decl = f"pub(crate) const {name}: [u8; {len(data)}] = [\n{body}\n];"
    else:
        decl = f"pub(crate) const {name}: &[u8] = &[\n{body}\n];"
    return f"/// {comment}\n{decl}\n"


def rust_str(name: str, text: str, comment: str) -> str:
    """Formats a plain ASCII string as a Rust `&str` constant. The text must need no escaping."""
    assert text.isascii() and '"' not in text and "\\" not in text, "string needs no escaping"
    return f'/// {comment}\npub(crate) const {name}: &str = "{text}";\n'
