import { describe, expect, it } from 'vitest';
import { matchShortcut, shortcutLabel, type KeyLike } from '../src/state/shortcuts';

function press(key: string, modifiers: { ctrl?: boolean; meta?: boolean; shift?: boolean; alt?: boolean } = {}): KeyLike {
  return {
    key,
    ctrlKey: modifiers.ctrl ?? false,
    metaKey: modifiers.meta ?? false,
    shiftKey: modifiers.shift ?? false,
    altKey: modifiers.alt ?? false,
  };
}

describe('lock vault shortcut', () => {
  it('runs on Ctrl Shift L on Linux and Windows, in either letter case', () => {
    expect(matchShortcut(press('L', { ctrl: true, shift: true }), 'other')).toEqual({ type: 'lock' });
    expect(matchShortcut(press('l', { ctrl: true, shift: true }), 'other')).toEqual({ type: 'lock' });
  });

  it('runs on Cmd Shift L on macOS, and not on the Ctrl chord there', () => {
    expect(matchShortcut(press('L', { meta: true, shift: true }), 'mac')).toEqual({ type: 'lock' });
    expect(matchShortcut(press('L', { ctrl: true, shift: true }), 'mac')).toBeNull();
    expect(matchShortcut(press('L', { meta: true, shift: true }), 'other')).toBeNull();
  });

  it('leaves plain Ctrl L to the shell, and ignores Alt in the chord', () => {
    expect(matchShortcut(press('l', { ctrl: true }), 'other')).toBeNull();
    expect(matchShortcut(press('L', { ctrl: true, shift: true, alt: true }), 'other')).toBeNull();
  });

  it('labels the action the way the sidebar and the menus show it', () => {
    expect(shortcutLabel({ type: 'lock' }, 'other')).toBe('Ctrl Shift L');
    expect(shortcutLabel({ type: 'lock' }, 'mac')).toBe('Cmd Shift L');
  });
});
