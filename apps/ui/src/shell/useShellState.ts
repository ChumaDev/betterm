// The state of the shell: the tabs with their refs, the host list, the open dialog, the palette, the sidebar and the SFTP
// panels. The action hooks in this folder read and write it through the ShellState that this hook returns.
import { useEffect, useMemo, useReducer, useRef, useState } from 'react';
import type { BettermApi } from '../api/types';
import type { MainView } from '../components/Sidebar';
import type { TranslateFn } from '../i18n/loader';
import { SessionIO } from '../state/sessionIO';
import { activeTab, initialTabsState, tabsReducer } from '../state/tabs';
import { useForkCount } from './useForkCount';
import { useHostList } from './useHostList';
import type { DialogState, ShellState } from './types';

export function useShellState(api: BettermApi, t: TranslateFn, onLock: (() => Promise<void>) | undefined): ShellState {
  const [tabs, dispatch] = useReducer(tabsReducer, initialTabsState);
  // Handlers read the newest state through this ref, so event callbacks never act on a stale tab list.
  const tabsRef = useRef(tabs);
  useEffect(() => {
    tabsRef.current = tabs;
  });
  const { hosts, setHosts, loadError, reloadHosts } = useHostList(api);
  const { forkCount, reloadForks } = useForkCount(api);
  const [view, setView] = useState<MainView>('sessions');
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [sidebarHidden, setSidebarHidden] = useState(false);
  // The tabs whose SFTP side panel is open. Each tab keeps its own setting, and a closed tab drops its entry.
  const [sftpTabs, setSftpTabs] = useState<string[]>([]);
  // True while the SFTP panel shows its own dialog, so the app shortcuts wait like they do for the other dialogs.
  const [panelModal, setPanelModal] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [knownModal, setKnownModal] = useState(false);

  const io = useMemo(() => new SessionIO(), []);
  const sizes = useRef(new Map<string, { cols: number; rows: number }>());
  const tabCounter = useRef(0);
  // Quick connect host records that the app has not removed yet, by tab id. Each one is removed once its connection
  // opens, when it fails, or when its tab closes.
  const temporaryHosts = useRef(new Map<string, string>());
  // Set once a lock starts. A connection that completes after it is closed at once, because the lock clears the tabs.
  const lockingRef = useRef(false);

  return {
    api,
    t,
    onLock,
    hosts,
    setHosts,
    forkCount,
    forksChanged: () => {
      void reloadHosts();
      void reloadForks();
    },
    loadError,
    hostById: (hostId) => hosts.find((host) => host.id === hostId),
    tabs,
    current: activeTab(tabs),
    dispatch,
    tabsRef,
    sizes,
    tabCounter,
    temporaryHosts,
    lockingRef,
    io,
    view,
    setView,
    dialog,
    setDialog,
    paletteOpen,
    setPaletteOpen,
    query,
    setQuery,
    sidebarHidden,
    setSidebarHidden,
    sftpTabs,
    setSftpTabs,
    setPanelModal,
    setKnownModal,
    notice,
    setNotice,
    modalOpen: dialog !== null || paletteOpen || panelModal || knownModal,
  };
}
