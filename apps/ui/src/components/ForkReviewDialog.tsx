// The conflict review (docs/DESIGN.md section 5.14): the forked items, and for the one selected, each of its versions side
// by side. A choice writes one resolution record through resolveFork, with the versions the user was shown. Edit and
// combine, and Keep edited, are not offered: they are not decided for every field. A fork-changed answer shows the error
// and loads the versions again, so the user chooses from what is there now. A deleted version asks for a named
// confirmation first, and only that confirmation writes it.
import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import type { ForkReview, ForkSummary } from '../api/types';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import '../styles/fork-review.css';
import { Dialog } from './Dialog';
import { ForkDeleteConfirm } from './ForkDeleteConfirm';
import { ForkHeadColumn } from './ForkHeadColumn';
import { forkItemText, forkKindText } from './forkMessages';
import { Icon } from './primitives';

interface ForkReviewDialogProps {
  onClose: () => void;
  /** Called after each choice, so the shell reloads the fork count and the host list. */
  onChanged: () => void;
}

/** The item on screen and its versions. They are one value, so a choice always names the versions that were shown. */
interface Shown {
  itemId: string;
  review: ForkReview;
}

export function ForkReviewDialog({ onClose, onChanged }: ForkReviewDialogProps) {
  const api = useApi();
  const { t } = useI18n();
  const titleId = useId();
  const [forks, setForks] = useState<ForkSummary[] | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [shown, setShown] = useState<Shown | null>(null);
  /** The head id of a deleted version that waits for its confirmation. */
  const [pendingDelete, setPendingDelete] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [loadFailed, setLoadFailed] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  /** Counts the loads, so an answer to a load that is no longer the latest is dropped. */
  const loads = useRef(0);

  /** Loads the list, then the versions of `keep` when it is still forked, or of the first fork otherwise. */
  const load = useCallback(
    async (keep: string | null) => {
      const request = ++loads.current;
      const isLatest = () => request === loads.current;
      try {
        const list = await api.listForks();
        if (!isLatest()) return;
        const next = list.find((fork) => fork.itemId === keep) ?? list[0] ?? null;
        setForks(list);
        setSelectedId(next?.itemId ?? null);
        const review = next ? await api.forkReview(next.itemId) : null;
        if (!isLatest()) return;
        setShown(next && review ? { itemId: next.itemId, review } : null);
        // A confirmation waits for the versions it was asked about, so a load that replaces them drops it.
        setPendingDelete(null);
        setLoadFailed(false);
      } catch {
        if (!isLatest()) return;
        setShown(null);
        setLoadFailed(true);
      }
    },
    [api],
  );

  useEffect(() => {
    void load(null);
  }, [load]);

  async function choose(headId: string) {
    if (!shown) return;
    const { itemId, review } = shown;
    setBusy(true);
    setNotice(null);
    try {
      await api.resolveFork(
        itemId,
        review.heads.map((head) => head.headId),
        headId,
      );
    } catch (thrown) {
      setNotice(failureText(t, toCoreError(thrown).code, ''));
    }
    onChanged();
    // A fork that closed drops out of the list. A fork that changed keeps its place, and its versions load again.
    setShown(null);
    await load(itemId);
    setBusy(false);
  }

  /** A version is written at once, unless it deletes the item: then the named confirmation asks first. */
  function requestChoice(headId: string) {
    if (shown?.review.heads.find((head) => head.headId === headId)?.deleted) setPendingDelete(headId);
    else void choose(headId);
  }

  function confirmDelete() {
    const headId = pendingDelete;
    setPendingDelete(null);
    if (headId !== null) void choose(headId);
  }

  function select(itemId: string) {
    // The list is held while a choice is written, so a choice made later cannot name another item's versions.
    if (busy) return;
    setNotice(null);
    setSelectedId(itemId);
    setShown(null);
    void load(itemId);
  }

  return (
    <>
      <Dialog labelledBy={titleId} onClose={onClose} variant="wide" dismissible={!busy}>
        <div className="dialog-body fork-body">
          <h2 id={titleId} className="dialog-title">
            {t('fork-title')}
          </h2>
          <p className="muted">{t('fork-intro')}</p>
          {notice !== null && (
            <p role="alert" className="fork-notice">
              <Icon name="alert" className="banner-icon" />
              <span>{notice}</span>
            </p>
          )}
          {loadFailed && (
            <p role="alert" className="fork-notice">
              <Icon name="alert" className="banner-icon" />
              <span>{t('fork-load-failed')}</span>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => void load(selectedId)}>
                {t('action-retry')}
              </button>
            </p>
          )}
          {!loadFailed && forks === null && <p className="muted">{t('fork-loading')}</p>}
          {forks !== null && forks.length === 0 && <p className="muted">{t('fork-empty')}</p>}
          {forks !== null && forks.length > 0 && (
            <div className="fork-layout">
              <ul className="fork-list" aria-label={t('fork-list-label')}>
                {forks.map((fork, position) => (
                  <li key={fork.itemId}>
                    <button
                      type="button"
                      className="fork-item"
                      aria-pressed={fork.itemId === selectedId}
                      disabled={busy}
                      onClick={() => select(fork.itemId)}
                    >
                      {t('fork-item', { kind: forkKindText(t, fork.kind), index: String(position + 1) })}
                    </button>
                  </li>
                ))}
              </ul>
              <div className="fork-heads">
                {shown === null && !loadFailed && <p className="muted">{t('fork-loading')}</p>}
                {shown?.review.heads.map((head, position) => (
                  <ForkHeadColumn
                    key={head.headId}
                    head={head}
                    index={position + 1}
                    busy={busy}
                    onChoose={requestChoice}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
        <div className="dialog-actions">
          <button type="button" className="btn btn-ghost" autoFocus data-initial-focus onClick={onClose} disabled={busy}>
            {t('action-close')}
          </button>
        </div>
      </Dialog>
      {pendingDelete !== null && shown !== null && (
        <ForkDeleteConfirm
          item={forkItemText(t, shown.review.kind, shown.review.heads)}
          onCancel={() => setPendingDelete(null)}
          onConfirm={confirmDelete}
        />
      )}
    </>
  );
}
