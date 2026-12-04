"""Encoding helpers, the header layout message, and the AAD of the slots and the records (ADR 0006, ADR 0007 and ADR 0011).

The layouts are written from the format description, not copied from the Rust encoder.
"""

from vectors_gen.inputs import (
    ATTEMPT_ID,
    ENVELOPE_VERSION,
    FORMAT_VERSION,
    HEADER_ID,
    HEADER_REVISION,
    KDF_ARGON2ID_ID,
    KDF_ITERATIONS,
    KDF_MEMORY_KIB,
    KDF_PARALLELISM,
    KEY_EPOCH,
    PARENT_IDS,
    PASSWORD_WRAP,
    RECORD_COUNT,
    RECORD_ID,
    RECORD_REVISION,
    RECOVERY_WRAP,
    SALT,
    VAULT_ID,
    WRITER_ID,
)


def u16(value: int) -> bytes:
    return value.to_bytes(2, "big")


def u32(value: int) -> bytes:
    return value.to_bytes(4, "big")


def u64(value: int) -> bytes:
    return value.to_bytes(8, "big")


def length_prefixed(data: bytes) -> bytes:
    return u32(len(data)) + data


def header_layout_message() -> bytes:
    """vault_id || format_version || header_id || writer || header_revision || key_epoch || attempt_id || parents || body
    || record_count (ADR 0011, D2 and D10).

    The parents are a u32 count and then each 16-byte header id. The body is as the file layout describes it.
    """
    body = (
        bytes([KDF_ARGON2ID_ID])
        + u32(KDF_MEMORY_KIB)
        + u32(KDF_ITERATIONS)
        + u32(KDF_PARALLELISM)
        + length_prefixed(SALT)
        + length_prefixed(PASSWORD_WRAP)
        + length_prefixed(RECOVERY_WRAP)
    )
    return (
        VAULT_ID
        + u32(FORMAT_VERSION)
        + HEADER_ID
        + WRITER_ID
        + u64(HEADER_REVISION)
        + u32(KEY_EPOCH)
        + ATTEMPT_ID
        + u32(len(PARENT_IDS))
        + b"".join(PARENT_IDS)
        + body
        + u32(RECORD_COUNT)
    )


def slot_aad(label: bytes) -> bytes:
    """vault_id || label || format_version (ADR 0006, Wraps and their AAD)."""
    return VAULT_ID + label + u32(FORMAT_VERSION)


def record_aad() -> bytes:
    """vault_id || key_epoch || envelope_version || record_id || revision (ADR 0007, record AAD)."""
    return VAULT_ID + u32(KEY_EPOCH) + u16(ENVELOPE_VERSION) + RECORD_ID + u64(RECORD_REVISION)
