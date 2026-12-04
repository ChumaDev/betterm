"""The fixed, non-secret inputs of the vectors, and the parameters they are generated with."""

# Fixed, non-secret inputs. They are patterns chosen for readability in the vectors.
VAULT_KEY = bytes(range(0x30, 0x50))  # 32 bytes
EXPORT_KEY = bytes(range(0x60, 0xA0))  # 64 bytes, the OPAQUE export key length
RECOVERY_KEY = bytes(range(0x70, 0x90))  # 32 bytes
VAULT_ID = bytes(range(0x01, 0x11))  # 16 bytes
RECORD_ID = bytes(range(0x21, 0x31))  # 16 bytes
SALT = bytes(range(0x40, 0x50))  # 16 bytes
PASSWORD_WRAP = bytes(range(0x50, 0x50 + 72))  # WRAP_LEN = 24 + 32 + 16
RECOVERY_WRAP = bytes(range(0x90, 0x90 + 72))
HEADER_REVISION = 7
RECORD_COUNT = 3  # records in the file the header heads; the header MAC covers it (ADR 0011, D2)
KEY_EPOCH = 0
FORMAT_VERSION = 2
ENVELOPE_VERSION = 1
RECORD_REVISION = 5
KDF_MEMORY_KIB = 65_536
KDF_ITERATIONS = 3
KDF_PARALLELISM = 1
MAC_INPUT = b"betterm header mac vector"
KDF_ARGON2ID_ID = 1
# D10 header fields, fixed patterns for the vectors (ADR 0011, D2 and D10).
HEADER_ID = bytes(range(0x11, 0x21))
WRITER_ID = bytes(range(0x31, 0x41))
ATTEMPT_ID = bytes(range(0x61, 0x71))
PARENT_IDS = [bytes(range(0x81, 0x91)), bytes(range(0xA1, 0xB1))]
# Argon2id vectors (ADR 0009). The parameters are typed here, not read from the Rust constants, so a change to
# constants.rs fails the Rust test until this script and the reference agree. Each tuple is (memory KiB, iterations, lanes).
DESKTOP_KDF = (131_072, 3, 4)  # DESKTOP_KDF_DEFAULTS: 128 MiB, t = 3, p = 4
MOBILE_KDF = (65_536, 3, 2)  # MOBILE_KDF_DEFAULTS: 64 MiB, t = 3, p = 2
KDF_PASSWORD = "betterm kdf vector password"  # fixed ASCII text; the Rust side passes its UTF-8 bytes
FOLDER_SALT = bytes(range(0xC0, 0xD0))  # 16 bytes, the minimum salt length (MIN_KDF_SALT_LEN)
DEVICE_SALT = bytes(range(0xB0, 0xC0))  # 16 bytes
