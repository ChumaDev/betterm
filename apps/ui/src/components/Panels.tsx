// The main-area panels that are not a terminal: the empty state and the Planned (M1) screens (docs/DESIGN.md 5.1, 5.13
// and 5.15). The Planned screens say what the screen will hold and when it arrives. They are not errors.
import { useI18n } from '../i18n/loader';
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

export function PlannedScreen({ view }: { view: Exclude<MainView, 'sessions'> }) {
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
      return (
        <div className="panel-empty">
          <Icon name="known-hosts" className="panel-icon" />
          <h1 className="panel-title">{t('planned-known-hosts-title')}</h1>
          {tag}
          <p className="muted">{t('planned-known-hosts-body')}</p>
        </div>
      );
    case 'settings':
      return (
        <div className="panel-empty">
          <Icon name="settings" className="panel-icon" />
          <h1 className="panel-title">{t('planned-settings-title')}</h1>
          {tag}
          <p className="muted">{t('planned-settings-body')}</p>
          <p className="muted small">{t('settings-language-stub')}</p>
        </div>
      );
  }
}

/** The SFTP side panel, which is Planned (M2). Its shortcut shows and hides this place, so the place says what it is. */
export function SftpPlaceholder() {
  const { t } = useI18n();
  return (
    <aside className="sftp-placeholder" aria-label={t('sftp-placeholder-title')}>
      <h2 className="sftp-title">{t('sftp-placeholder-title')}</h2>
      <span className="tag">{t('tag-planned-m2')}</span>
      <p className="muted small">{t('sftp-placeholder-body')}</p>
    </aside>
  );
}
