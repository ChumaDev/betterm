// The activity reports of the UI (docs/DESIGN.md section 5.15). Input events arrive many times a second, but the shell needs
// only one report per interval to restart its auto-lock count.

/** How often the UI reports activity to the shell, in milliseconds. */
export const ACTIVITY_INTERVAL_MS = 10_000;

/**
 * Wraps `send` so that it runs at most once per `intervalMs`. The first call runs at once. A call inside the interval is
 * dropped, and the first call after the interval runs. `now` is the clock, so tests can pass their own.
 */
export function throttle(send: () => void, intervalMs: number, now: () => number = Date.now): () => void {
  let last: number | null = null;
  return () => {
    const current = now();
    if (last === null || current - last >= intervalMs) {
      last = current;
      send();
    }
  };
}
