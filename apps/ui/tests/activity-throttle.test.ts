// The activity reports of the UI (docs/DESIGN.md section 5.15): one report per interval, the first at once.
import { describe, expect, it } from 'vitest';
import { ACTIVITY_INTERVAL_MS, throttle } from '../src/state/activity';

describe('throttle', () => {
  it('runs the first call at once, drops the calls inside the interval, and runs the first call after it', () => {
    let now = 1_000;
    const sentAt: number[] = [];
    const report = throttle(() => sentAt.push(now), 10_000, () => now);

    report();
    now += 2_000;
    report();
    now += 7_000;
    report();
    expect(sentAt).toEqual([1_000]);

    now += 1_000;
    report();
    expect(sentAt).toEqual([1_000, 11_000]);
  });

  it('the shell is told at most every ten seconds', () => {
    expect(ACTIVITY_INTERVAL_MS).toBe(10_000);
  });
});
