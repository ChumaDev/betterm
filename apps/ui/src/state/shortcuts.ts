// Application shortcuts (docs/DESIGN.md section 6, Linux and Windows column). Application commands use the Shift variant
// of a readline letter, so the shell keeps Ctrl letters. Ctrl K is the one exception: the palette opens even when the
// terminal has focus.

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
  | { type: 'settings' };

export interface KeyLike {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

/** Returns the action for a key press, or null when the press is not an application shortcut. */
export function matchShortcut(event: KeyLike): ShortcutAction | null {
  if (!event.ctrlKey || event.altKey || event.metaKey) return null;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;

  if (key === 'Tab') return { type: event.shiftKey ? 'previous-tab' : 'next-tab' };
  if (!event.shiftKey) {
    if (key === 'k') return { type: 'palette' };
    if (key === ',') return { type: 'settings' };
    if (/^[1-9]$/.test(key)) return { type: 'go-to-tab', index: Number(key) };
    return null;
  }
  switch (key) {
    case 'n':
      return { type: 'new-host' };
    case 't':
      return { type: 'new-tab' };
    case 'w':
      return { type: 'close-tab' };
    case 'r':
      return { type: 'reconnect' };
    case 'b':
      return { type: 'toggle-sidebar' };
    default:
      return null;
  }
}
