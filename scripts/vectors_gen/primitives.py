"""The reference primitives, from the Python `cryptography` package: HKDF-SHA256, HMAC-SHA256 and Argon2id."""

from cryptography.hazmat.primitives import hashes, hmac
from cryptography.hazmat.primitives.kdf.argon2 import Argon2id
from cryptography.hazmat.primitives.kdf.hkdf import HKDF


def hkdf(ikm: bytes, info: bytes) -> bytes:
    return HKDF(algorithm=hashes.SHA256(), length=32, salt=None, info=info).derive(ikm)


def hmac_sha256(key: bytes, message: bytes) -> bytes:
    mac = hmac.HMAC(key, hashes.SHA256())
    mac.update(message)
    return mac.finalize()


def argon2id(password: bytes, salt: bytes, params: tuple[int, int, int]) -> bytes:
    """Argon2id, version 0x13, 32-byte output, no secret and no associated data (RFC 9106)."""
    memory_kib, iterations, lanes = params
    kdf = Argon2id(salt=salt, length=32, iterations=iterations, lanes=lanes, memory_cost=memory_kib)
    return kdf.derive(password)
