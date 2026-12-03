// The SFTP side panel for one tab's host (docs/DESIGN.md section 5.10). It opens its own SSH connection with the stored
// credentials of the host, lists the home folder, and runs the file operations. The host-key flow matches connect:
// an unknown key asks the user to trust it, and a changed key is blocked. The panel owns its session, so the session
// closes when the panel unmounts, which happens when the panel closes or its tab closes.
//
// Native file pickers are used inside Tauri. In the browser they return null, and the panel then uses a fixed file name,
// so the mock records the call without touching a disk.
import { useEffect, useId, useReducer, useState, type FormEvent, type KeyboardEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { isNativeDialogAvailable, pickFileToUpload, pickSaveLocation } from '../api/dialog';
import { toCoreError } from '../api/errors';
import type { HostView, SftpEntry } from '../api/types';
import { failureText } from '../i18n/failure';
import { useI18n, type TranslateFn } from '../i18n/loader';
import { hostAddress } from '../state/hosts';
import {
  basenameOf,
  breadcrumbSegments,
  formatSize,
  initialSftpState,
  joinPath,
  parentPath,
  sftpReducer,
} from '../state/sftp';
import { ConfirmDialog } from './ConfirmDialog';
import { Dialog } from './Dialog';
import { HostKeyDialog } from './HostKeyDialog';
import { Icon, IconButton, cx } from './primitives';

/** The file a browser run uploads, since the browser has no native picker. The mock never reads it. */
const MOCK_UPLOAD_NAME = 'sample-upload.txt';
/** The file name a browser run downloads to, for the same reason. */
const MOCK_DOWNLOAD_NAME = 'sample-download.txt';

interface SftpPanelProps {
  host: HostView;
  /** Closes the panel. The session it holds closes with it. */
  onClose: () => void;
  /** Reports when the panel shows a dialog of its own, so the app's shortcuts wait while one is open. */
  onModalChange?: (open: boolean) => void;
  /** Opens the Known hosts screen from the changed-key prompt. */
  onReviewKnownHosts?: () => void;
}

type Overlay = { kind: 'new-folder' } | { kind: 'rename'; entry: SftpEntry } | { kind: 'delete'; entry: SftpEntry } | null;

export function SftpPanel({ host, onClose, onModalChange, onReviewKnownHosts }: SftpPanelProps) {
  const { t, locale } = useI18n();
  const api = useApi();
  const [state, dispatch] = useReducer(sftpReducer, initialSftpState);
  // Each attempt opens a new session. `trust` is set once the user has trusted an unknown host key.
  const [attempt, setAttempt] = useState({ trust: false, count: 0 });
  const [overlay, setOverlay] = useState<Overlay>(null);

  // Opening: sftp_open, then sftp_home. The cleanup closes a session that opened after the panel went away.
  useEffect(() => {
    let cancelled = false;
    let opened: string | null = null;
    dispatch({ type: 'opening' });
    void (async () => {
      try {
        const sftpId = await api.sftpOpen(host.id, attempt.trust);
        opened = sftpId;
        if (cancelled) {
          void api.sftpClose(sftpId).catch(() => undefined);
          return;
        }
        const home = await api.sftpHome(sftpId);
        if (cancelled) return;
        dispatch({ type: 'opened', sftpId, home });
      } catch (thrown) {
        if (cancelled) return;
        const error = toCoreError(thrown);
        if (error.code === 'host-key-unknown') {
          dispatch({ type: 'trust-needed', fingerprint: error.detail });
        } else if (error.code === 'host-key-changed') {
          dispatch({ type: 'blocked', fingerprint: error.detail });
        } else {
          dispatch({ type: 'open-failed', code: error.code });
        }
      }
    })();
    return () => {
      cancelled = true;
      if (opened !== null) void api.sftpClose(opened).catch(() => undefined);
    };
  }, [api, host.id, attempt]);

  // Listing: whenever the reducer sets a target folder, the panel loads it. A load that is overtaken by a newer target
  // is ignored, so the listing always matches the last folder asked for.
  const { sftpId, target } = state;
  useEffect(() => {
    if (state.phase !== 'ready' || sftpId === null || target === null) return;
    let stale = false;
    dispatch({ type: 'listing' });
    api.sftpList(sftpId, target).then(
      (entries) => {
        if (!stale) dispatch({ type: 'listed', path: target, entries });
      },
      (thrown: unknown) => {
        if (!stale) dispatch({ type: 'list-failed', code: toCoreError(thrown).code });
      },
    );
    return () => {
      stale = true;
    };
  }, [api, state.phase, sftpId, target]);

  const ready = state.phase === 'ready' && sftpId !== null;
  const canAct = ready && !state.busy;
  const hasFolder = state.path !== '';
  const showingDialog = overlay !== null || state.phase === 'trust' || state.phase === 'blocked';

  useEffect(() => {
    onModalChange?.(showingDialog);
  }, [onModalChange, showingDialog]);
  useEffect(() => () => onModalChange?.(false), [onModalChange]);

  /** Runs a file operation. The reducer marks the panel busy, and the folder reloads when the operation succeeds. */
  async function runOperation(task: (id: string) => Promise<void>, codeFor: (code: string) => string = (code) => code) {
    if (sftpId === null || state.busy) return;
    dispatch({ type: 'busy' });
    try {
      await task(sftpId);
      dispatch({ type: 'op-finished', code: null });
    } catch (thrown) {
      dispatch({ type: 'op-finished', code: codeFor(toCoreError(thrown).code) });
    }
  }

  async function upload() {
    if (!canAct || !hasFolder) return;
    const folder = state.path;
    const picked = await pickFileToUpload(t('sftp-upload-dialog-title'));
    // A cancel in a native dialog returns null too, so the browser fallback only applies when no native dialog exists.
    if (picked === null && isNativeDialogAvailable()) return;
    const localPath = picked ?? MOCK_UPLOAD_NAME;
    const name = basenameOf(localPath);
    if (name === '') return;
    await runOperation((id) => api.sftpUpload(id, localPath, joinPath(folder, name)));
  }

  async function download(entry: SftpEntry) {
    if (!canAct) return;
    const picked = await pickSaveLocation(entry.name, t('sftp-download-dialog-title'));
    if (picked === null && isNativeDialogAvailable()) return;
    const localPath = picked ?? MOCK_DOWNLOAD_NAME;
    await runOperation((id) => api.sftpDownload(id, entry.path, localPath));
  }

  function enter(entry: SftpEntry) {
    if (!canAct) return;
    dispatch({ type: 'enter', entry });
  }

  async function createFolder(name: string) {
    setOverlay(null);
    const folder = state.path;
    await runOperation((id) => api.sftpMkdir(id, joinPath(folder, name)));
  }

  async function rename(entry: SftpEntry, name: string) {
    setOverlay(null);
    await runOperation((id) => api.sftpRename(id, entry.path, joinPath(parentPath(entry.path), name)));
  }

  async function remove(entry: SftpEntry) {
    setOverlay(null);
    // The server removes a folder only when it is empty, and it refuses a non-empty one with the generic SFTP failure.
    // That case gets its own sentence, which says what to do next.
    const folderCode = (code: string) => (code === 'sftp-failed' ? 'sftp-folder-not-removed' : code);
    await runOperation(
      (id) => api.sftpRemove(id, entry.path, entry.kind === 'dir'),
      entry.kind === 'dir' ? folderCode : undefined,
    );
  }

  const crumbs = breadcrumbSegments(state.path);

  return (
    <aside className="sftp-panel" aria-label={t('sftp-panel-label', { host: host.name })}>
      <header className="sftp-head">
        <div className="sftp-heading">
          <h2 className="sftp-title">{t('sftp-title')}</h2>
          <span className="sftp-host mono">{hostAddress(host)}</span>
        </div>
        <IconButton icon="close" label={t('action-close')} onClick={onClose} />
      </header>

      {hasFolder && (
        <nav className="sftp-crumbs" aria-label={t('sftp-breadcrumb-label')}>
          <ol>
            {crumbs.map((crumb, index) => {
              const last = index === crumbs.length - 1;
              return (
                <li key={`${index}-${crumb.name}`} className="sftp-crumb-item">
                  {crumb.path === null ? (
                    <span className="sftp-crumb-gap" aria-hidden="true">
                      {crumb.name}
                    </span>
                  ) : (
                    <button
                      type="button"
                      className="sftp-crumb"
                      aria-current={last ? 'page' : undefined}
                      disabled={!canAct || last}
                      onClick={() => dispatch({ type: 'crumb', path: crumb.path ?? '/' })}
                    >
                      {crumb.name}
                    </button>
                  )}
                  {!last && <Icon name="chevron-right" className="sftp-crumb-sep" />}
                </li>
              );
            })}
          </ol>
        </nav>
      )}

      <div className="sftp-toolbar">
        <button
          type="button"
          className="btn btn-ghost btn-sm"
          disabled={!canAct || state.path === '' || state.path === '/'}
          onClick={() => dispatch({ type: 'parent' })}
        >
          <Icon name="arrow-up" className="btn-icon" />
          {t('sftp-parent')}
        </button>
        <button
          type="button"
          className="btn btn-ghost btn-sm"
          disabled={!canAct || !hasFolder}
          onClick={() => setOverlay({ kind: 'new-folder' })}
        >
          <Icon name="plus" className="btn-icon" />
          {t('sftp-action-new-folder')}
        </button>
        <button type="button" className="btn btn-ghost btn-sm" disabled={!canAct || !hasFolder} onClick={() => void upload()}>
          <Icon name="upload" className="btn-icon" />
          {t('sftp-action-upload')}
        </button>
        <IconButton
          icon="reconnect"
          label={t('action-refresh')}
          className="sftp-refresh"
          disabled={!canAct || !hasFolder}
          onClick={() => dispatch({ type: 'refresh' })}
        />
      </div>

      {state.error !== null && (
        <div className="banner banner-danger sftp-error" role="alert">
          <Icon name="alert" className="banner-icon" />
          <p>{failureText(t, state.error, host.name)}</p>
          {state.phase === 'ready' && (
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => dispatch({ type: 'retry' })}>
              {t('action-retry')}
            </button>
          )}
          <button type="button" className="btn btn-ghost btn-sm" onClick={() => dispatch({ type: 'dismiss-error' })}>
            {t('action-close')}
          </button>
        </div>
      )}

      {state.phase === 'opening' && (
        <p className="sftp-status muted" role="status">
          {t('sftp-opening')}
        </p>
      )}
      {state.phase === 'failed' && (
        <div className="sftp-status">
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => setAttempt((current) => ({ trust: false, count: current.count + 1 }))}
          >
            {t('action-retry')}
          </button>
        </div>
      )}
      {state.phase === 'ready' && state.listing && (
        <p className="sftp-status muted" role="status">
          {t('sftp-loading')}
        </p>
      )}
      {state.phase === 'ready' && !state.listing && hasFolder && state.entries.length === 0 && (
        <p className="sftp-status muted">{t('sftp-empty')}</p>
      )}

      {hasFolder && state.entries.length > 0 && (
        <ul className={cx('sftp-list', state.listing && 'is-loading')} aria-label={t('sftp-files-label')}>
          {state.entries.map((entry) => (
            <EntryRow
              key={entry.path}
              entry={entry}
              locale={locale}
              t={t}
              canAct={canAct}
              onOpen={enter}
              onDownload={(item) => void download(item)}
              onRename={(item) => setOverlay({ kind: 'rename', entry: item })}
              onDelete={(item) => setOverlay({ kind: 'delete', entry: item })}
            />
          ))}
        </ul>
      )}

      {overlay?.kind === 'new-folder' && (
        <NameDialog
          title={t('sftp-new-folder-title')}
          initial=""
          confirmLabel={t('action-create-folder')}
          onCancel={() => setOverlay(null)}
          onConfirm={(name) => void createFolder(name)}
        />
      )}
      {overlay?.kind === 'rename' && (
        <NameDialog
          title={t('sftp-rename-title', { name: overlay.entry.name })}
          initial={overlay.entry.name}
          confirmLabel={t('action-rename')}
          onCancel={() => setOverlay(null)}
          onConfirm={(name) => void rename(overlay.entry, name)}
        />
      )}
      {overlay?.kind === 'delete' && (
        <ConfirmDialog
          id="sftp-delete"
          title={t('sftp-delete-title', { name: overlay.entry.name })}
          body={overlay.entry.kind === 'dir' ? t('sftp-delete-folder-body') : t('sftp-delete-file-body')}
          cancelLabel={t('action-cancel')}
          confirmLabel={t('action-delete')}
          onCancel={() => setOverlay(null)}
          onConfirm={() => void remove(overlay.entry)}
        />
      )}

      {state.phase === 'trust' && (
        <HostKeyDialog
          mode="unknown"
          host={host.name}
          address={`${host.hostname}:${host.port}`}
          fingerprint={state.fingerprint}
          onTrust={() => setAttempt((current) => ({ trust: true, count: current.count + 1 }))}
          onClose={onClose}
        />
      )}
      {state.phase === 'blocked' && (
        <HostKeyDialog
          mode="changed"
          host={host.name}
          address={`${host.hostname}:${host.port}`}
          fingerprint={state.fingerprint}
          onReview={onReviewKnownHosts}
          onClose={onClose}
        />
      )}
    </aside>
  );
}

interface EntryRowProps {
  entry: SftpEntry;
  locale: string;
  t: TranslateFn;
  canAct: boolean;
  onOpen: (entry: SftpEntry) => void;
  onDownload: (entry: SftpEntry) => void;
  onRename: (entry: SftpEntry) => void;
  onDelete: (entry: SftpEntry) => void;
}

/** One row: a folder opens on a double click or Enter, and each row has its own actions. */
function EntryRow({ entry, locale, t, canAct, onOpen, onDownload, onRename, onDelete }: EntryRowProps) {
  const isDir = entry.kind === 'dir';
  const size = isDir ? null : formatSize(entry.size);
  const modified =
    entry.modifiedMs === null ? null : new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }).format(entry.modifiedMs);
  const meta = [size, modified].filter((part): part is string => part !== null).join(' · ');

  const openOnKey = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    if (canAct) onOpen(entry);
  };

  return (
    <li className="sftp-row">
      <div className="sftp-main">
        {isDir ? (
          <button
            type="button"
            className="sftp-name"
            title={t('sftp-open-folder-hint')}
            onDoubleClick={() => onOpen(entry)}
            onKeyDown={openOnKey}
          >
            <Icon name="folder" className="sftp-icon" />
            <span className="sftp-name-text">{entry.name}</span>
          </button>
        ) : (
          <span className="sftp-name is-file">
            <span className="sftp-icon-gap" aria-hidden="true" />
            <span className="sftp-name-text">{entry.name}</span>
          </span>
        )}
        {meta !== '' && <span className="sftp-meta mono">{meta}</span>}
      </div>
      <div className="sftp-actions">
        {!isDir && (
          <button type="button" className="btn btn-ghost btn-sm" disabled={!canAct} onClick={() => onDownload(entry)}>
            {t('sftp-row-download')}
          </button>
        )}
        <button type="button" className="btn btn-ghost btn-sm" disabled={!canAct} onClick={() => onRename(entry)}>
          {t('sftp-row-rename')}
        </button>
        <button type="button" className="btn btn-ghost btn-sm sftp-remove" disabled={!canAct} onClick={() => onDelete(entry)}>
          {t('sftp-row-delete')}
        </button>
      </div>
    </li>
  );
}

interface NameDialogProps {
  title: string;
  initial: string;
  confirmLabel: string;
  onCancel: () => void;
  onConfirm: (name: string) => void;
}

/** A dialog that asks for one name, for a new folder or a rename. The name may not be empty or hold a slash. */
function NameDialog({ title, initial, confirmLabel, onCancel, onConfirm }: NameDialogProps) {
  const { t } = useI18n();
  const ids = useId();
  const headingId = `${ids}-title`;
  const inputId = `${ids}-name`;
  const errorId = `${ids}-error`;
  const [name, setName] = useState(initial);
  const [submitted, setSubmitted] = useState(false);
  const trimmed = name.trim();
  const problem: 'sftp-name-required' | 'error-invalid-path' | null =
    trimmed === '' ? 'sftp-name-required' : trimmed.includes('/') || trimmed === '.' || trimmed === '..' ? 'error-invalid-path' : null;
  const shown = submitted && problem !== null;

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitted(true);
    if (problem === null) onConfirm(trimmed);
  }

  return (
    <Dialog labelledBy={headingId} onClose={onCancel}>
      <form onSubmit={submit} noValidate>
        <div className="dialog-body">
          <h2 id={headingId} className="dialog-title">
            {title}
          </h2>
          <div className="field">
            <label htmlFor={inputId}>{t('sftp-name-label')}</label>
            <input
              id={inputId}
              data-initial-focus
              value={name}
              onChange={(event) => setName(event.target.value)}
              autoComplete="off"
              spellCheck={false}
              aria-invalid={shown ? true : undefined}
              aria-describedby={shown ? errorId : undefined}
            />
            {shown && problem !== null && (
              <p id={errorId} className="field-error">
                <Icon name="alert" className="field-error-icon" />
                {t(problem)}
              </p>
            )}
          </div>
        </div>
        <div className="dialog-actions">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            {t('action-cancel')}
          </button>
          <button type="submit" className="btn btn-primary">
            {confirmLabel}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
