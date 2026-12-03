import { describe, expect, it } from 'vitest';
import { filterPaletteItems, paletteActionItems, type PaletteAction, type PaletteActionContext } from '../src/state/palette';

const titles: Record<PaletteAction, string> = {
  'new-host': 'New host',
  'new-tab': 'New tab',
  'quick-connect': 'Quick connect',
  'edit-host': 'Edit host',
  'close-tab': 'Close tab',
  reconnect: 'Reconnect',
  settings: 'Settings',
  'toggle-sidebar': 'Hide sidebar',
};

const context = (overrides: Partial<PaletteActionContext> = {}): PaletteActionContext => ({
  titles,
  hasTab: false,
  tabFailed: false,
  platform: 'other',
  ...overrides,
});

const titlesOf = (items: ReturnType<typeof paletteActionItems>) => items.map((item) => item.title);

describe('palette action list', () => {
  it('offers Quick connect, New host, New tab and Settings with no tab open', () => {
    expect(titlesOf(paletteActionItems(context()))).toEqual(['New host', 'New tab', 'Quick connect', 'Settings', 'Hide sidebar']);
  });

  it('adds Close tab when a tab is open, and Reconnect only when that tab has failed', () => {
    expect(titlesOf(paletteActionItems(context({ hasTab: true })))).toEqual([
      'New host',
      'New tab',
      'Quick connect',
      'Close tab',
      'Settings',
      'Hide sidebar',
    ]);
    expect(titlesOf(paletteActionItems(context({ hasTab: true, tabFailed: true })))).toEqual([
      'New host',
      'New tab',
      'Quick connect',
      'Close tab',
      'Reconnect',
      'Settings',
      'Hide sidebar',
    ]);
  });

  it('finds Quick connect by a search for quick, in the actions scope and in the whole list', () => {
    const items = paletteActionItems(context());
    expect(titlesOf(filterPaletteItems(items, 'quick'))).toEqual(['Quick connect']);
    expect(titlesOf(filterPaletteItems(items, '>quick'))).toEqual(['Quick connect']);
  });

  it('shows the shortcut of each action for the platform, and none for Quick connect', () => {
    const other = paletteActionItems(context({ hasTab: true }));
    const mac = paletteActionItems(context({ hasTab: true, platform: 'mac' }));
    const shortcutOf = (items: typeof other, title: string) => {
      const item = items.find((entry) => entry.kind === 'action' && entry.title === title);
      return item?.kind === 'action' ? item.shortcut : undefined;
    };
    expect(shortcutOf(other, 'New host')).toBe('Ctrl Shift N');
    expect(shortcutOf(mac, 'New host')).toBe('Cmd N');
    expect(shortcutOf(mac, 'New tab')).toBe('Cmd T');
    expect(shortcutOf(mac, 'Close tab')).toBe('Cmd W');
    expect(shortcutOf(other, 'Quick connect')).toBeNull();
  });
});

describe('palette sidebar action', () => {
  it('offers the sidebar toggle, the way back when the sidebar is hidden', () => {
    const toggle = paletteActionItems(context()).find((item) => item.kind === 'action' && item.action === 'toggle-sidebar');
    expect(toggle).toMatchObject({ kind: 'action', title: 'Hide sidebar', shortcut: 'Ctrl Shift B' });
  });
});
