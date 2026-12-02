// The sync settings: the sync folder of this device, one sync pass, and joining the vault from the folder (ADR 0011). The
// screen names what happened and what Betterm did, and it never blames the user. The folder path is local to this device.
import { useEffect, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import type { SyncPassView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { Icon } from './primitives';

export function SyncSettings() {
  const api = useApi();
  const { t } = useI18n();
  const [folder, setFolder] = useState<string | null>(null);
  const [draft, setDraft] = useState('');
  const [pass, setPass] = useState<SyncPassView | null>(null);
  const [joinCode, setJoinCode] = useState('');
  const [joinPassword, setJoinPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getSyncFolder()
      .then((path) => {
        setFolder(path);
        setDraft(path ?? '');
      })
      .catch(() => setError(t('sync-error-unknown')));
    // The folder is read once when the screen opens. `t` is not a dependency, so a language change keeps the text shown.
  }, [api]);

  /** The sentence for a failed call. Each code has its own line, and an unknown code gets the general one. */
  function messageFor(thrown: unknown): string {
    switch (toCoreError(thrown).code) {
      case 'unreachable':
        return t('sync-error-unreachable');
      case 'vault-integrity':
        return t('sync-error-integrity');
      case 'recovery-invalid':
        return t('sync-error-recovery-invalid');
      case 'vault-exists':
        return t('sync-error-vault-exists');
      case 'vault-locked':
        return t('sync-error-vault-locked');
      case 'vault-absent':
        return t('sync-error-vault-absent');
      case 'invalid-input':
        return t('sync-error-invalid-input');
      case 'not-implemented':
        return t('sync-error-not-implemented');
      default:
        return t('sync-error-unknown');
    }
  }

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
      setError(messageFor(thrown));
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
      setError(messageFor(thrown));
    }
    setBusy(false);
  }

  async function join(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await api.joinFromSyncFolder(joinCode, joinPassword);
      setJoinCode('');
      setJoinPassword('');
      setNotice(t('sync-joined'));
    } catch (thrown) {
      setError(messageFor(thrown));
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
        <p className="muted small">{folder === null ? t('sync-folder-none') : folder}</p>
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

      <h2 className="panel-subtitle">{t('sync-join-title')}</h2>
      <p className="muted">{t('sync-join-body')}</p>
      <form className="vault-form" onSubmit={join}>
        <div className="field">
          <label htmlFor="sync-join-code">{t('sync-join-code')}</label>
          <input
            id="sync-join-code"
            type="text"
            value={joinCode}
            onChange={(event) => setJoinCode(event.target.value)}
            spellCheck={false}
            autoComplete="off"
            className="mono"
            disabled={busy}
          />
        </div>
        <div className="field">
          <label htmlFor="sync-join-password">{t('sync-join-password')}</label>
          <input
            id="sync-join-password"
            type="password"
            value={joinPassword}
            onChange={(event) => setJoinPassword(event.target.value)}
            autoComplete="new-password"
            disabled={busy}
          />
        </div>
        <button
          type="submit"
          className="btn btn-ghost"
          disabled={busy || joinCode.trim() === '' || joinPassword === ''}
        >
          {t('sync-join-submit')}
        </button>
      </form>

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
