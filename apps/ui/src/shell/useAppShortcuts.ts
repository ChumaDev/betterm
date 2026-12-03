// The keyboard shortcuts of the shell. The listener is registered once, in the capture phase, so Ctrl K reaches the palette
// even while the terminal has focus. It is removed while a modal is open, so the shortcuts wait for it.
import { useEffect, useRef } from 'react';
import { CURRENT_PLATFORM, matchShortcut, type ShortcutAction } from '../state/shortcuts';
import { activeTab, adjacentTabId } from '../state/tabs';
import type { ShellState } from './types';
import type { TabActions } from './useTabActions';

export interface ShortcutActions {
  tabs: TabActions;
  reconnectTab: (tabId: string) => void;
  lockNow: () => Promise<void>;
}

export function useAppShortcuts(shell: ShellState, actions: ShortcutActions): void {
  const { tabsRef, modalOpen, setPaletteOpen, setDialog, setView, setSidebarHidden } = shell;
  const { closeTab, activateTab, toggleSftp } = actions.tabs;
  const { reconnectTab, lockNow } = actions;

  function runShortcut(action: ShortcutAction) {
    const state = tabsRef.current;
    const active = activeTab(state);
    switch (action.type) {
      case 'palette':
        setPaletteOpen(true);
        break;
      case 'new-tab':
        setDialog({ kind: 'host-picker' });
        break;
      case 'new-host':
        setDialog({ kind: 'add-host', presetName: '' });
        break;
      case 'close-tab':
        if (active) closeTab(active.id);
        break;
      case 'next-tab':
      case 'previous-tab': {
        const next = adjacentTabId(state, action.type === 'next-tab' ? 1 : -1);
        if (next) activateTab(next);
        break;
      }
      case 'go-to-tab': {
        const target = state.tabs[action.index - 1];
        if (target) activateTab(target.id);
        break;
      }
      case 'reconnect':
        if (active) reconnectTab(active.id);
        break;
      case 'toggle-sidebar':
        setSidebarHidden((hidden) => !hidden);
        break;
      case 'settings':
        setView('settings');
        break;
      case 'sftp-toggle':
        if (active) toggleSftp(active.id);
        break;
      case 'lock':
        void lockNow();
        break;
    }
  }

  // The listener is registered once, in the capture phase, so Ctrl K reaches the palette even while the terminal has
  // focus. It reads the handler through a ref, so it always runs the code of the latest render.
  const shortcutHandler = useRef(runShortcut);
  shortcutHandler.current = runShortcut;
  useEffect(() => {
    if (modalOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      const action = matchShortcut(event, CURRENT_PLATFORM);
      if (action === null) return;
      event.preventDefault();
      event.stopPropagation();
      shortcutHandler.current(action);
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [modalOpen]);
}
