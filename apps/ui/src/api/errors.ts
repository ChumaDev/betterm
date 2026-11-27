import type { CoreError } from './types';

/** A failure from the backend. `code` is one of the contract codes, or `ui-unknown` for anything else. */
export class CoreErrorException extends Error {
  readonly code: string;
  readonly detail: string | null;

  constructor(code: string, detail: string | null = null) {
    // The message carries the code only. The detail can hold a fingerprint, and it is never copied into a message.
    super(`backend error: ${code}`);
    this.name = 'CoreErrorException';
    this.code = code;
    this.detail = detail;
  }
}

/** Turns whatever a rejected command threw into a CoreErrorException. */
export function toCoreError(thrown: unknown): CoreErrorException {
  if (thrown instanceof CoreErrorException) return thrown;
  if (typeof thrown === 'object' && thrown !== null && 'code' in thrown) {
    const candidate = thrown as Partial<CoreError>;
    if (typeof candidate.code === 'string') {
      return new CoreErrorException(candidate.code, typeof candidate.detail === 'string' ? candidate.detail : null);
    }
  }
  return new CoreErrorException('ui-unknown', null);
}
