// The language the user picked in Settings. It is a per-computer convenience, not a secret, so it lives in localStorage.
// Storage can be missing or throw (a private window, blocked site data), and then the app follows the system language.
export const SYSTEM_LANGUAGE = 'system';

const PREFERENCE_KEY = 'betterm.language';

/** Reads the saved choice. A value that is neither `system` nor one of the available locales counts as no choice. */
export function readLanguagePreference(available: readonly string[]): string {
  try {
    const stored = window.localStorage.getItem(PREFERENCE_KEY);
    return stored !== null && (stored === SYSTEM_LANGUAGE || available.includes(stored)) ? stored : SYSTEM_LANGUAGE;
  } catch {
    return SYSTEM_LANGUAGE;
  }
}

/** Saves the choice. When storage refuses, the choice still applies for this session. */
export function writeLanguagePreference(value: string): void {
  try {
    window.localStorage.setItem(PREFERENCE_KEY, value);
  } catch {
    // The choice holds until the app closes.
  }
}

