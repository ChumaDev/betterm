// The sync settings: the sync folder of this device, and one sync pass (ADR 0011). The forms that take the vault from the
// folder are in SyncRecoveryForms. The screen names what happened and what Betterm did, and it never blames the user. The
// folder path is local to this device.
import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import type { SyncPassView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { Icon } from './primitives';
import { SyncRecoveryForms } from './SyncRecoveryForms';
import { syncFailureText } from './syncMessages';

export function SyncSettings() {
  const api = useApi();
  const { t } = useI18n();
  const [folder, setFolder] = useState<string | null>(null);
  const [draft, setDraft] = useState('');
  const [pass, setPass] = useState<SyncPassView | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // A read that fails is not the same as no folder: the screen says so and offers a retry.
  const [readFailed, setReadFailed] = useState(false);

  const readFolder = useCallback(() => {
    setReadFailed(false);
    api
      .getSyncFolder()
      .then((path) => {
        setFolder(path);
        setDraft(path ?? '');
      })
      .catch(() => setReadFailed(true));
  }, [api]);

  // The folder is read when the screen opens. `t` is not a dependency, so a language change keeps the text shown.
  useEffect(() => {
    readFolder();
  }, [readFolder]);

  async function saveFolder(event: FormEvent) {
    event.preventDefault();
    const path = draft.trim();
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await api.setSyncFolder(path);
      setFolder(path);
      setNotice(t('sync-folder-saved'));
    } catch (thrown) {
      setError(syncFailureText(t, thrown));
    }
    setBusy(false);
  }

  async function syncNow() {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      setPass(await api.syncNow());
    } catch (thrown) {
      setError(syncFailureText(t, thrown));
    }
    setBusy(false);
  }

  return (
    <div className="panel-body sync-settings">
      <h1 className="panel-title">
        <Icon name="settings" className="panel-icon" /> {t('settings-sync-title')}
      </h1>
      <p className="muted">{t('settings-sync-body')}</p>

      <form className="vault-form" onSubmit={saveFolder}>
        <div className="field">
          <label htmlFor="sync-folder">{t('sync-folder-label')}</label>
          <input
            id="sync-folder"
            type="text"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            spellCheck={false}
            className="mono"
            disabled={busy}
          />
        </div>
        <p className="muted small">
          {folder !== null ? folder : readFailed ? t('sync-folder-read-failed') : t('sync-folder-none')}
          {readFailed && (
            <>
              {' '}
              <button type="button" className="btn btn-ghost btn-sm" onClick={readFolder}>
                {t('action-retry')}
              </button>
            </>
          )}
        </p>
        <button type="submit" className="btn btn-ghost" disabled={busy || draft.trim() === ''}>
          {t('sync-folder-save')}
        </button>
      </form>

      <div className="sync-now">
        <button type="button" className="btn btn-primary" onClick={syncNow} disabled={busy || folder === null}>
          {busy ? t('sync-busy') : t('sync-now')}
        </button>
        {pass && (
          <p className="muted small">
            {t('sync-result', {
              sent: String(pass.recordsPushed),
              received: String(pass.recordsPulled),
              refused: String(pass.recordsRefused),
              waiting: String(pass.recordsPending),
            })}
            {!pass.headerSelected && ` ${t('sync-result-no-header')}`}
          </p>
        )}
      </div>

      <SyncRecoveryForms />

      {notice && <p className="muted small">{notice}</p>}
      <p className="muted small">{t('settings-language-stub')}</p>
      {error && (
        <p className="field-error" role="alert">
          <Icon name="alert" className="field-error-icon" /> {error}
        </p>
      )}
    </div>
  );
}
