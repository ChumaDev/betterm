// The keyboard map: one table of application shortcuts, the platform each one applies on, and the label a menu or the
// palette shows for it (docs/DESIGN.md section 6, docs/design/ux-conventions.md "Shortcuts").
//
// Each binding lists its chords per platform. On macOS a command takes Cmd (meta) where the convention gives Mod. On
// Linux and Windows the commands use the Shift variant of a readline letter, so the shell keeps the plain Ctrl letters
// (ux-conventions, open conflict 1, which the maintainer decides). Ctrl K opens the palette on every platform, because
// the palette must open while the terminal has focus.
//
// A chord matches only when its modifiers are exactly the ones pressed: Alt is never part of a shortcut, and Cmd and
// Ctrl are told apart. So Ctrl K does not match Cmd K on macOS, and each key press maps to at most one action.

export type Platform = 'mac' | 'other';

export type ShortcutAction =
  | { type: 'palette' }
  | { type: 'new-host' }
  | { type: 'new-tab' }
  | { type: 'close-tab' }
  | { type: 'next-tab' }
  | { type: 'previous-tab' }
  | { type: 'go-to-tab'; index: number }
  | { type: 'reconnect' }
  | { type: 'toggle-sidebar' }
  | { type: 'settings' }
  | { type: 'sftp-toggle' }
  | { type: 'lock' };

/** One key with its modifiers. `key` is lowercase for letters, as the matcher compares them. */
export interface Chord {
  key: string;
  meta?: boolean;
  ctrl?: boolean;
  shift?: boolean;
}

export interface Binding {
  action: ShortcutAction;
  /** The chords that run the action on macOS. The first one is the label the menus show. */
  mac: readonly Chord[];
  /** The chords that run the action on Linux and Windows. The first one is the label the menus show. */
  other: readonly Chord[];
}

const ctrl = (key: string, shift = false): Chord => ({ key, ctrl: true, shift });
const cmd = (key: string, shift = false): Chord => ({ key, meta: true, shift });

/** The keyboard map. Read it through matchShortcut and shortcutLabel; the tests read it too. */
export const KEYMAP: readonly Binding[] = [
  { action: { type: 'palette' }, mac: [cmd('k'), ctrl('k')], other: [ctrl('k')] },
  { action: { type: 'new-host' }, mac: [cmd('n'), ctrl('n', true)], other: [ctrl('n', true)] },
  { action: { type: 'new-tab' }, mac: [cmd('t'), ctrl('t', true)], other: [ctrl('t', true)] },
  { action: { type: 'close-tab' }, mac: [cmd('w'), ctrl('w', true)], other: [ctrl('w', true)] },
  { action: { type: 'next-tab' }, mac: [ctrl('Tab')], other: [ctrl('Tab')] },
  { action: { type: 'previous-tab' }, mac: [ctrl('Tab', true)], other: [ctrl('Tab', true)] },
  { action: { type: 'reconnect' }, mac: [ctrl('r', true)], other: [ctrl('r', true)] },
  { action: { type: 'toggle-sidebar' }, mac: [ctrl('b', true)], other: [ctrl('b', true)] },
  { action: { type: 'settings' }, mac: [ctrl(',')], other: [ctrl(',')] },
  { action: { type: 'sftp-toggle' }, mac: [cmd('m', true)], other: [ctrl('m', true)] },
  // Lock vault (docs/DESIGN.md section 5.3, ux-conventions Shortcuts).
  { action: { type: 'lock' }, mac: [cmd('l', true)], other: [ctrl('l', true)] },
  ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map(
    (index): Binding => ({
      action: { type: 'go-to-tab', index },
      mac: [ctrl(String(index))],
      other: [ctrl(String(index))],
    }),
  ),
];

/** The platform of the running page. Anything that is not macOS uses the Linux and Windows map. */
export function detectPlatform(nav: { platform?: string; userAgent?: string } | undefined = globalNavigator()): Platform {
  const text = `${nav?.platform ?? ''} ${nav?.userAgent ?? ''}`;
  return /\bmac|iphone|ipad|ipod|darwin/i.test(text) ? 'mac' : 'other';
}

function globalNavigator(): { platform?: string; userAgent?: string } | undefined {
  return typeof navigator === 'undefined' ? undefined : navigator;
}

/** The platform the app runs on, read once. Components use it for labels, and matchShortcut uses it by default. */
export const CURRENT_PLATFORM: Platform = detectPlatform();

export interface KeyLike {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

function chordsFor(binding: Binding, platform: Platform): readonly Chord[] {
  return platform === 'mac' ? binding.mac : binding.other;
}

function sameAction(a: ShortcutAction, b: ShortcutAction): boolean {
  if (a.type !== b.type) return false;
  return a.type !== 'go-to-tab' || a.index === (b as { index: number }).index;
}

function chordMatches(chord: Chord, event: KeyLike, key: string): boolean {
  return (
    chord.key === key &&
    (chord.meta ?? false) === event.metaKey &&
    (chord.ctrl ?? false) === event.ctrlKey &&
    (chord.shift ?? false) === event.shiftKey
  );
}

/** Returns the action for a key press, or null when the press is not an application shortcut. */
export function matchShortcut(event: KeyLike, platform: Platform = CURRENT_PLATFORM): ShortcutAction | null {
  if (event.altKey) return null;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  for (const binding of KEYMAP) {
    if (chordsFor(binding, platform).some((chord) => chordMatches(chord, event, key))) return binding.action;
  }
  return null;
}

/** The label of the first chord of an action on a platform, such as "Cmd K" or "Ctrl Shift N". Null when unmapped. */
export function shortcutLabel(action: ShortcutAction, platform: Platform = CURRENT_PLATFORM): string | null {
  const binding = KEYMAP.find((entry) => sameAction(entry.action, action));
  const chord = binding ? chordsFor(binding, platform)[0] : undefined;
  if (!chord) return null;
  const parts: string[] = [];
  if (chord.meta) parts.push('Cmd');
  if (chord.ctrl) parts.push('Ctrl');
  if (chord.shift) parts.push('Shift');
  parts.push(chord.key.length === 1 ? chord.key.toUpperCase() : chord.key);
  return parts.join(' ');
}
