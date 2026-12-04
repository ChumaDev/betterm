// The shell's state as the action hooks in this folder see it. useShellState builds it on each render. Each hook reads
// the fields it needs and writes the state through the setters and refs in it.
import type { Dispatch, RefObject, SetStateAction } from 'react';
import type { BettermApi, HostView, ImportResult } from '../api/types';
import type { MainView } from '../components/Sidebar';
import type { TranslateFn } from '../i18n/loader';
import type { SessionIO } from '../state/sessionIO';
import type { Tab, TabsAction, TabsState } from '../state/tabs';

/** The dialog the shell shows, if any. */
export type DialogState =
  | { kind: 'add-host'; presetName: string }
  | { kind: 'host-key-unknown'; tabId: string; host: HostView; fingerprint: string | null }
  | { kind: 'host-key-changed'; tabId: string; host: HostView; fingerprint: string | null }
  | { kind: 'remove-host'; host: HostView }
  | { kind: 'edit-host'; host: HostView }
  | { kind: 'import-result'; result: ImportResult }
  | { kind: 'host-picker' }
  /** `replaceTabId` names a tab that the connection replaces, such as a failed Quick connect tab being reconnected. */
  | { kind: 'quick-connect'; initial: string; replaceTabId: string | null }
  /** The conflict review (docs/DESIGN.md section 5.14). */
  | { kind: 'fork-review' };

type Setter<T> = Dispatch<SetStateAction<T>>;

export interface ShellState {
  readonly api: BettermApi;
  readonly t: TranslateFn;
  /** Locks the vault. Undefined when the shell runs without the gate, so it has no lock action. */
  readonly onLock: (() => Promise<void>) | undefined;
  readonly hosts: HostView[];
  readonly setHosts: Setter<HostView[]>;
  /** The number of forked items. The banner in the sidebar shows it. */
  readonly forkCount: number;
  /** Reloads the host list and the fork count after a fork is chosen, since a fork hides the list until then. */
  readonly forksChanged: () => void;
  readonly loadError: string | null;
  readonly hostById: (hostId: string) => HostView | undefined;
  readonly tabs: TabsState;
  /** The active tab, if any. */
  readonly current: Tab | null;
  readonly dispatch: Dispatch<TabsAction>;
  readonly tabsRef: RefObject<TabsState>;
  readonly sizes: RefObject<Map<string, { cols: number; rows: number }>>;
  readonly tabCounter: RefObject<number>;
  /** Quick connect host ids by tab id. */
  readonly temporaryHosts: RefObject<Map<string, string>>;
  /** Set once a lock starts. */
  readonly lockingRef: RefObject<boolean>;
  readonly io: SessionIO;
  readonly view: MainView;
  readonly setView: Setter<MainView>;
  readonly dialog: DialogState | null;
  readonly setDialog: Setter<DialogState | null>;
  readonly paletteOpen: boolean;
  readonly setPaletteOpen: Setter<boolean>;
  readonly query: string;
  readonly setQuery: Setter<string>;
  readonly sidebarHidden: boolean;
  readonly setSidebarHidden: Setter<boolean>;
  readonly sftpTabs: string[];
  readonly setSftpTabs: Setter<string[]>;
  readonly setPanelModal: Setter<boolean>;
  readonly setKnownModal: Setter<boolean>;
  readonly notice: string | null;
  readonly setNotice: Setter<string | null>;
  /** True while a dialog, the palette, the SFTP panel's dialog or the known hosts dialog is open. */
  readonly modalOpen: boolean;
}
