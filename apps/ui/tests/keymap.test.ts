import { describe, expect, it } from 'vitest';
import {
  KEYMAP,
  detectPlatform,
  matchShortcut,
  shortcutLabel,
  type Chord,
  type KeyLike,
  type ShortcutAction,
} from '../src/state/shortcuts';

/** The key event a user makes to press the chord. A shifted letter arrives as its capital, as the browser reports it. */
function eventFor(chord: Chord): KeyLike {
  return {
    key: chord.shift && chord.key.length === 1 ? chord.key.toUpperCase() : chord.key,
    ctrlKey: chord.ctrl ?? false,
    metaKey: chord.meta ?? false,
    shiftKey: chord.shift ?? false,
    altKey: false,
  };
}

const press = (key: string, modifiers: Partial<KeyLike> = {}): KeyLike => ({
  key,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  metaKey: false,
  ...modifiers,
});

describe('keyboard map', () => {
  it('gives every binding at least one chord on each platform', () => {
    for (const binding of KEYMAP) {
      expect(binding.mac.length, JSON.stringify(binding.action)).toBeGreaterThan(0);
      expect(binding.other.length, JSON.stringify(binding.action)).toBeGreaterThan(0);
    }
  });

  it('matches every chord of every binding to its own action, on both platforms', () => {
    for (const platform of ['mac', 'other'] as const) {
      for (const binding of KEYMAP) {
        for (const chord of platform === 'mac' ? binding.mac : binding.other) {
          expect(matchShortcut(eventFor(chord), platform), `${platform} ${JSON.stringify(chord)}`).toEqual(
            binding.action,
          );
        }
      }
    }
  });

  it('gives no two actions the same chord on one platform', () => {
    for (const platform of ['mac', 'other'] as const) {
      const seen = new Map<string, ShortcutAction>();
      for (const binding of KEYMAP) {
        for (const chord of platform === 'mac' ? binding.mac : binding.other) {
          const id = JSON.stringify([chord.key, chord.meta ?? false, chord.ctrl ?? false, chord.shift ?? false]);
          const previous = seen.get(id);
          expect(previous, `${platform} ${id} is bound twice`).toBeUndefined();
          seen.set(id, binding.action);
        }
      }
    }
  });

  it('never gives a plain Ctrl letter to an application command, except the palette on Ctrl K', () => {
    for (const binding of KEYMAP) {
      for (const chord of [...binding.mac, ...binding.other]) {
        const plainCtrlLetter = chord.ctrl && !chord.shift && !chord.meta && /^[a-z]$/.test(chord.key);
        if (plainCtrlLetter) expect(chord.key, JSON.stringify(binding.action)).toBe('k');
      }
    }
  });

  it('uses Cmd only on macOS, and never on Linux or Windows', () => {
    for (const binding of KEYMAP) {
      for (const chord of binding.other) expect(chord.meta ?? false).toBe(false);
    }
  });

  it('maps the Mod commands of the convention to Cmd on macOS and to Ctrl Shift elsewhere', () => {
    expect(matchShortcut(press('k', { metaKey: true }), 'mac')).toEqual({ type: 'palette' });
    expect(matchShortcut(press('n', { metaKey: true }), 'mac')).toEqual({ type: 'new-host' });
    expect(matchShortcut(press('t', { metaKey: true }), 'mac')).toEqual({ type: 'new-tab' });
    expect(matchShortcut(press('w', { metaKey: true }), 'mac')).toEqual({ type: 'close-tab' });
    expect(matchShortcut(press('m', { metaKey: true, shiftKey: true }), 'mac')).toEqual({ type: 'sftp-toggle' });
    expect(matchShortcut(press('N', { ctrlKey: true, shiftKey: true }), 'other')).toEqual({ type: 'new-host' });
    expect(matchShortcut(press('T', { ctrlKey: true, shiftKey: true }), 'other')).toEqual({ type: 'new-tab' });
    expect(matchShortcut(press('W', { ctrlKey: true, shiftKey: true }), 'other')).toEqual({ type: 'close-tab' });
    expect(matchShortcut(press('M', { ctrlKey: true, shiftKey: true }), 'other')).toEqual({ type: 'sftp-toggle' });
  });

  it('does not run Mod commands with the wrong modifier', () => {
    expect(matchShortcut(press('k', { ctrlKey: true }), 'mac')).toEqual({ type: 'palette' });
    expect(matchShortcut(press('k', { metaKey: true }), 'other')).toBeNull();
    expect(matchShortcut(press('n', { metaKey: true }), 'other')).toBeNull();
    expect(matchShortcut(press('m', { ctrlKey: true, shiftKey: true }), 'mac')).toBeNull();
    expect(matchShortcut(press('m', { metaKey: true, shiftKey: true }), 'other')).toBeNull();
  });

  it('keeps Ctrl Tab and Ctrl Shift Tab for both platforms', () => {
    for (const platform of ['mac', 'other'] as const) {
      expect(matchShortcut(press('Tab', { ctrlKey: true }), platform)).toEqual({ type: 'next-tab' });
      expect(matchShortcut(press('Tab', { ctrlKey: true, shiftKey: true }), platform)).toEqual({ type: 'previous-tab' });
    }
  });

  it('ignores Alt in every combination', () => {
    expect(matchShortcut(press('k', { ctrlKey: true, altKey: true }), 'other')).toBeNull();
    expect(matchShortcut(press('k', { metaKey: true, altKey: true }), 'mac')).toBeNull();
  });
});

describe('shortcut labels', () => {
  it('names the first chord of each action for the platform', () => {
    expect(shortcutLabel({ type: 'palette' }, 'mac')).toBe('Cmd K');
    expect(shortcutLabel({ type: 'palette' }, 'other')).toBe('Ctrl K');
    expect(shortcutLabel({ type: 'new-host' }, 'mac')).toBe('Cmd N');
    expect(shortcutLabel({ type: 'new-host' }, 'other')).toBe('Ctrl Shift N');
    expect(shortcutLabel({ type: 'close-tab' }, 'other')).toBe('Ctrl Shift W');
    expect(shortcutLabel({ type: 'sftp-toggle' }, 'mac')).toBe('Cmd Shift M');
    expect(shortcutLabel({ type: 'settings' }, 'other')).toBe('Ctrl ,');
    expect(shortcutLabel({ type: 'next-tab' }, 'other')).toBe('Ctrl Tab');
    expect(shortcutLabel({ type: 'go-to-tab', index: 3 }, 'other')).toBe('Ctrl 3');
  });

  it('returns null for an action the map does not hold', () => {
    expect(shortcutLabel({ type: 'go-to-tab', index: 12 }, 'other')).toBeNull();
  });

  it('gives every mapped action a label on both platforms', () => {
    for (const binding of KEYMAP) {
      expect(shortcutLabel(binding.action, 'mac')).not.toBeNull();
      expect(shortcutLabel(binding.action, 'other')).not.toBeNull();
    }
  });
});

describe('platform detection', () => {
  it('finds macOS from the platform string or the user agent', () => {
    expect(detectPlatform({ platform: 'MacIntel' })).toBe('mac');
    expect(detectPlatform({ platform: '', userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)' })).toBe('mac');
  });

  it('uses the Linux and Windows map for everything else', () => {
    expect(detectPlatform({ platform: 'Win32' })).toBe('other');
    expect(detectPlatform({ platform: 'Linux x86_64', userAgent: 'Mozilla/5.0 (X11; Linux x86_64)' })).toBe('other');
    expect(detectPlatform(undefined)).toBe('other');
  });
});
