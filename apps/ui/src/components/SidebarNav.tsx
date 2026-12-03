// The sidebar entries for the views other than the terminal: Keychain, Known hosts and Settings (docs/DESIGN.md section 5.1).
// Keychain and Settings are still Planned (M1), so they carry the planned tag. Known hosts is built, so it does not.
import { useI18n } from '../i18n/loader';
import { Icon, cx } from './primitives';
import type { MainView } from './Sidebar';

interface NavEntry {
  target: Exclude<MainView, 'sessions'>;
  icon: 'key' | 'known-hosts' | 'settings';
  label: string;
  planned: boolean;
}

interface SidebarNavProps {
  view: MainView;
  onSelectView: (view: MainView) => void;
}

export function SidebarNav({ view, onSelectView }: SidebarNavProps) {
  const { t } = useI18n();
  const entries: NavEntry[] = [
    { target: 'keychain', icon: 'key', label: t('nav-keychain'), planned: true },
    { target: 'known-hosts', icon: 'known-hosts', label: t('nav-known-hosts'), planned: false },
    { target: 'settings', icon: 'settings', label: t('nav-settings'), planned: false },
  ];
  return (
    <ul className="nav-list">
      {entries.map((entry) => (
        <li key={entry.target}>
          <button
            type="button"
            className={cx('nav-item', view === entry.target && 'is-current')}
            aria-current={view === entry.target ? 'page' : undefined}
            onClick={() => onSelectView(entry.target)}
          >
            <Icon name={entry.icon} />
            <span className="nav-label">{entry.label}</span>
            {entry.planned && <span className="tag">{t('tag-planned')}</span>}
          </button>
        </li>
      ))}
    </ul>
  );
}
