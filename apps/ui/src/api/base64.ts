// Standard base64 for session bytes. The contract carries terminal data as base64, so binary input and output survive.

export function encodeBase64(bytes: Uint8Array): string {
  let binary = '';
  // Chunked so that a large paste does not exceed the argument limit of String.fromCharCode.
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

export function decodeBase64(text: string): Uint8Array {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

const encoder = new TextEncoder();

/** Encodes text as UTF-8 and then as base64, which is how keyboard input reaches session_write. */
export function encodeTextBase64(text: string): string {
  return encodeBase64(encoder.encode(text));
}
