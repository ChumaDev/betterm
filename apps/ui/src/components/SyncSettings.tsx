// The sync settings: the sync folder of this device, and one sync pass (ADR 0011). Taking a vault from the folder is on the
// vault screens, because it needs no unlocked app. The screen names what happened and what Betterm did, and it never blames
// the user. The folder path is local to this device.
import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import type { SyncPassView, SyncStatusView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { Icon } from './primitives';
import { syncFailureText } from './syncMessages';

export function SyncSettings() {
  const api = useApi();
  const { t } = useI18n();
  const [folder, setFolder] = useState<string | null>(null);
  const [draft, setDraft] = useState('');
  const [pass, setPass] = useState<SyncPassView | null>(null);
  // The last automatic pass. The shell keeps it, so a screen opened later still shows it, and new passes arrive while open.
  const [auto, setAuto] = useState<SyncStatusView | null>(null);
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

  // The last automatic pass is read once when the screen opens, and then each pass reports itself while the screen is open.
  useEffect(() => {
    api
      .getSyncStatus()
      .then((status) => setAuto(status))
      .catch(() => undefined);
    return api.onSyncStatus((status) => setAuto(status));
  }, [api]);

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
    <div className="sync-settings">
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

      <div className="sync-auto">
        {auto?.pass && (
          <p className="muted small" role="status">
            {t('sync-auto-result', {
              sent: String(auto.pass.recordsPushed),
              received: String(auto.pass.recordsPulled),
              refused: String(auto.pass.recordsRefused),
              waiting: String(auto.pass.recordsPending),
            })}
          </p>
        )}
        {auto?.error && (
          <p className="muted small" role="status">
            <Icon name="alert" className="field-error-icon" />{' '}
            {t('sync-auto-failed', { reason: syncFailureText(t, auto.error) })}
          </p>
        )}
        {auto === null && folder !== null && <p className="muted small">{t('sync-auto-none')}</p>}
      </div>

      {notice && <p className="muted small">{notice}</p>}
      {error && (
        <p className="field-error" role="alert">
          <Icon name="alert" className="field-error-icon" /> {error}
        </p>
      )}
    </div>
  );
}
