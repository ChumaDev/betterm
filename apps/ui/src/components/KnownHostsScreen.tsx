// The Known hosts screen (docs/DESIGN.md section 5.13): every stored host key, current and replaced, with its fingerprint
// and its dates. A reset or a remove reloads the list, so the table always shows what the vault holds.
import { useCallback, useEffect, useState } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import type { KnownHostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import '../styles/known-hosts.css';
import { RemoveDialog, ResetDialog } from './KnownHostDialogs';
import { KnownHostRow } from './KnownHostRow';
import { Icon } from './primitives';

type Notice = 'known-load-failed' | 'known-gone' | 'error-unknown' | 'error-vault-locked' | 'error-vault-absent';

interface Pending {
  kind: 'reset' | 'remove';
  record: KnownHostView;
}

/** The notice for a change that failed. A key that is already gone gets its own line. */
function noticeFor(code: string): Notice {
  if (code === 'not-found') return 'known-gone';
  if (code === 'vault-locked') return 'error-vault-locked';
  if (code === 'vault-absent') return 'error-vault-absent';
  return 'error-unknown';
}

export function KnownHostsScreen({ onModalChange }: { onModalChange?: (open: boolean) => void } = {}) {
  const api = useApi();
  const { t } = useI18n();
  const [records, setRecords] = useState<KnownHostView[] | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  const reload = useCallback(async () => {
    try {
      setRecords(await api.listKnownHosts());
      // A list that loads again clears the load failure. Other notices stay until the next change.
      setNotice((current) => (current === 'known-load-failed' ? null : current));
    } catch {
      setNotice('known-load-failed');
    }
  }, [api]);

  useEffect(() => {
    void reload();
  }, [reload]);

  // The confirmation is a modal, so the app's shortcuts stay off while it is open.
  useEffect(() => {
    onModalChange?.(pending !== null);
  }, [pending, onModalChange]);
  useEffect(() => () => onModalChange?.(false), [onModalChange]);

  async function confirm() {
    if (!pending) return;
    setBusy(true);
    setNotice(null);
    try {
      if (pending.kind === 'reset') await api.resetKnownHost(pending.record.id);
      else await api.removeKnownHost(pending.record.id);
    } catch (thrown) {
      setNotice(noticeFor(toCoreError(thrown).code));
    }
    setPending(null);
    setBusy(false);
    await reload();
  }

  return (
    <section className="known-screen" aria-labelledby="known-title">
      <header className="known-head">
        <h1 id="known-title" className="panel-title">
          {t('known-title')}
        </h1>
        <p className="muted">{t('known-intro')}</p>
      </header>
      {notice && (
        <p role="alert" className="known-notice">
          {t(notice)}
          {notice === 'known-load-failed' && (
            <>
              {' '}
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => void reload()}>
                {t('action-retry')}
              </button>
            </>
          )}
        </p>
      )}
      {records !== null && records.length === 0 && (
        <div className="panel-empty">
          <Icon name="known-hosts" className="panel-icon" />
          <h2 className="known-empty-title">{t('known-empty-title')}</h2>
          <p className="muted">{t('known-empty-body')}</p>
        </div>
      )}
      {records !== null && records.length > 0 && (
        <div className="known-table-wrap">
          <table className="known-table" aria-label={t('known-title')}>
            <thead>
              <tr>
                <th scope="col">{t('known-col-host')}</th>
                <th scope="col">{t('known-col-fingerprint')}</th>
                <th scope="col">{t('known-col-first-verified')}</th>
                <th scope="col">{t('known-col-last-used')}</th>
                <th scope="col">{t('known-col-status')}</th>
                <th scope="col" />
              </tr>
            </thead>
            <tbody>
              {records.map((record) => (
                <KnownHostRow
                  key={record.id}
                  record={record}
                  onReset={(target) => setPending({ kind: 'reset', record: target })}
                  onRemove={(target) => setPending({ kind: 'remove', record: target })}
                />
              ))}
            </tbody>
          </table>
        </div>
      )}
      {pending?.kind === 'reset' && (
        <ResetDialog
          record={pending.record}
          busy={busy}
          onCancel={() => setPending(null)}
          onConfirm={() => void confirm()}
        />
      )}
      {pending?.kind === 'remove' && (
        <RemoveDialog record={pending.record} onCancel={() => setPending(null)} onConfirm={() => void confirm()} />
      )}
    </section>
  );
}
