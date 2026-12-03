// The main-area panels that are not a terminal: the empty state, the Known hosts screen (docs/DESIGN.md 5.13) and the
// Planned (M2) screens (docs/DESIGN.md 5.15). The Planned screens say what the screen will hold and when it arrives. They
// are not errors. The SFTP panel is its own component (SftpPanel.tsx).
import { useI18n } from '../i18n/loader';
import { KnownHostsScreen } from './KnownHostsScreen';
import { LanguageChooser } from './LanguageChooser';
import { SyncSettings } from './SyncSettings';
import { Icon } from './primitives';
import type { MainView } from './Sidebar';

export function EmptySession({ onNewTab }: { onNewTab: () => void }) {
  const { t } = useI18n();
  return (
    <div className="panel-empty">
      <h1 className="panel-title">{t('empty-title')}</h1>
      <p className="muted">{t('empty-body')}</p>
      <button type="button" className="btn btn-primary" onClick={onNewTab}>
        {t('action-new-tab')}
      </button>
    </div>
  );
}

/**
 * The main area for a view other than the terminal. The name predates the Known hosts screen: that case now shows the
 * built screen, not a planned notice. Rename it when App.tsx is split (App.tsx is over 200 lines and not touched here).
 */
export function PlannedScreen({
  view,
  onModalChange,
}: {
  view: Exclude<MainView, 'sessions'>;
  /** Reports when the Known hosts screen opens a confirmation, so the global shortcuts wait for it. */
  onModalChange?: (open: boolean) => void;
}) {
  const { t } = useI18n();
  const tag = <span className="tag">{t('tag-planned')}</span>;

  switch (view) {
    case 'keychain':
      return (
        <div className="panel-empty">
          <Icon name="key" className="panel-icon" />
          <h1 className="panel-title">{t('planned-keychain-title')}</h1>
          {tag}
          <p className="muted">{t('planned-keychain-body')}</p>
        </div>
      );
    case 'known-hosts':
      return <KnownHostsScreen onModalChange={onModalChange} />;
    case 'settings':
      // One scrolling body for both sections, so a tall screen scrolls instead of squeezing one section.
      return (
        <div className="panel-body">
          <SyncSettings />
          <LanguageChooser />
        </div>
      );
  }
}
