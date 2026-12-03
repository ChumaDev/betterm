// The language section of Settings (docs/DESIGN.md section 5.12). `System default` follows the operating system's
// languages. A named language is kept on this computer and switches the whole interface at once.
import { useId } from 'react';
import { AVAILABLE_LOCALES, useI18n } from '../i18n/loader';
import { SYSTEM_LANGUAGE } from '../i18n/preference';

export function LanguageChooser() {
  const { t, languagePreference, setLanguagePreference } = useI18n();
  const ids = useId();
  const headingId = `${ids}-title`;
  const selectId = `${ids}-select`;

  return (
    <section className="settings-section" aria-labelledby={headingId}>
      <h2 id={headingId} className="panel-subtitle">
        {t('settings-language-title')}
      </h2>
      <p className="muted">{t('settings-language-body')}</p>
      <div className="field">
        <label htmlFor={selectId}>{t('settings-language-label')}</label>
        <select
          id={selectId}
          value={languagePreference}
          onChange={(event) => setLanguagePreference(event.target.value)}
        >
          <option value={SYSTEM_LANGUAGE}>{t('settings-language-system')}</option>
          {AVAILABLE_LOCALES.map((locale) => (
            <option key={locale} value={locale}>
              {locale === 'ru' ? t('language-name-ru') : t('language-name-en-us')}
            </option>
          ))}
        </select>
      </div>
    </section>
  );
}
