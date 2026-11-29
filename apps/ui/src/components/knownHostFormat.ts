// Pure helpers for the Known hosts screen: how a fingerprint is shortened, how a saved date reads, and whether a typed
// host name matches the host it is meant to confirm.

/** Shortens text in the middle to `max` characters, keeping its start and its end, so both stay in view. */
export function middleTruncate(text: string, max = 28): string {
  if (text.length <= max) return text;
  const keep = max - 1;
  const head = Math.ceil(keep / 2);
  const tail = keep - head;
  return `${text.slice(0, head)}…${text.slice(text.length - tail)}`;
}

/** A time in Unix seconds as a date in the locale, such as "26 Nov 2026". */
export function formatSavedDate(seconds: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(seconds * 1000);
}

/** True when the typed text names the host. The comparison ignores case and the spaces around the text. */
export function namesHost(typed: string, hostname: string): boolean {
  return typed.trim().toLowerCase() === hostname.toLowerCase();
}
