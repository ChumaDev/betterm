// The command palette's items and what running one does. The host items come first, then the actions. Running an item
// closes the palette.
import { useMemo } from 'react';
import { hostAddress } from '../state/hosts';
import { paletteActionItems, type PaletteItem } from '../state/palette';
import { CURRENT_PLATFORM } from '../state/shortcuts';
import type { ConnectionActions } from './useConnectionActions';
import type { ShellState } from './types';
import type { TabActions } from './useTabActions';

export interface PaletteActions {
  paletteItems: PaletteItem[];
  runPaletteItem: (item: PaletteItem) => void;
}

export interface PaletteDeps {
  tabs: TabActions;
  connections: ConnectionActions;
}

export function usePalette(shell: ShellState, deps: PaletteDeps): PaletteActions {
  const { hosts, hostById, current, sidebarHidden, t, setPaletteOpen, setDialog, setView, setSidebarHidden } = shell;
  const { closeTab, sftpAvailable } = deps.tabs;
  const { openHost, openQuickConnect, reconnectTab } = deps.connections;

  // The active tab's saved host, which Edit host in the palette edits. Quick connect tabs have none.
  const editableHost = current !== null && sftpAvailable(current) ? hostById(current.hostId) ?? null : null;

  const paletteItems = useMemo<PaletteItem[]>(() => {
    const items: PaletteItem[] = hosts.map(
      (host): PaletteItem => ({
        kind: 'host',
        id: `host-${host.id}`,
        hostId: host.id,
        title: host.name,
        subtitle: hostAddress(host),
      }),
    );
    items.push(
      ...paletteActionItems({
        titles: {
          'new-host': t('action-new-host'),
          'new-tab': t('action-new-tab'),
          'quick-connect': t('action-quick-connect'),
          'edit-host': t('action-edit-host'),
          'close-tab': t('action-close-tab'),
          reconnect: t('action-reconnect'),
          settings: t('nav-settings'),
          'toggle-sidebar': t(sidebarHidden ? 'action-show-sidebar' : 'action-hide-sidebar'),
        },
        hasTab: current !== null,
        tabFailed: current !== null && (current.status === 'closed' || current.status === 'error'),
        hostEditable: editableHost !== null,
        platform: CURRENT_PLATFORM,
      }),
    );
    return items;
  }, [hosts, current, editableHost, sidebarHidden, t]);

  function runPaletteItem(item: PaletteItem) {
    setPaletteOpen(false);
    if (item.kind === 'host') {
      const host = hostById(item.hostId);
      if (host) openHost(host);
      return;
    }
    switch (item.action) {
      case 'new-host':
        setDialog({ kind: 'add-host', presetName: item.presetName ?? '' });
        break;
      case 'new-tab':
        setDialog({ kind: 'host-picker' });
        break;
      case 'quick-connect':
        openQuickConnect();
        break;
      case 'edit-host':
        if (editableHost) setDialog({ kind: 'edit-host', host: editableHost });
        break;
      case 'close-tab':
        if (current) closeTab(current.id);
        break;
      case 'reconnect':
        if (current) reconnectTab(current.id);
        break;
      case 'settings':
        setView('settings');
        break;
      case 'toggle-sidebar':
        setSidebarHidden((hidden) => !hidden);
        break;
    }
  }

  return { paletteItems, runPaletteItem };
}
