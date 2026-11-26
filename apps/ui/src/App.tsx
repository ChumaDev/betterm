import { useI18n } from './i18n/loader';

// Sample values for this scaffold. The vault and the sync engine supply the real ones.
const SAMPLE_HOST = 'router';
const SAMPLE_SAVED_ON = new Date(2026, 9, 3);
const SAMPLE_PENDING_CHANGES = 2;

export function App() {
  const { locale, t } = useI18n();
  const savedDate = new Intl.DateTimeFormat(locale, {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  }).format(SAMPLE_SAVED_ON);

  return (
    <main className="screen">
      <section className="lock" aria-labelledby="lock-heading">
        <h1 id="lock-heading">{t('lock-title')}</h1>
        <form onSubmit={(event) => event.preventDefault()}>
          <label htmlFor="master-password">{t('lock-password-label')}</label>
          <input id="master-password" name="master-password" type="password" autoComplete="current-password" />
          <button type="submit">{t('lock-unlock-button')}</button>
        </form>
      </section>

      <section className="banner" role="alert">
        <h2>{t('host-key-changed-title', { host: SAMPLE_HOST })}</h2>
        <p>{t('host-key-changed-body', { savedDate })}</p>
        <div className="actions">
          <button type="button">{t('host-key-changed-close')}</button>
          <button type="button">{t('host-key-changed-review')}</button>
        </div>
      </section>

      <p role="status">{t('sync-pending-count', { count: SAMPLE_PENDING_CHANGES })}</p>
      <p className="muted">{t('rotation-help-text')}</p>
      <p className="muted">{t('settings-language-stub')}</p>
    </main>
  );
}
