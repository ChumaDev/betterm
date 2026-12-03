// The file list of the SFTP side panel (docs/DESIGN.md section 5.10): one row per entry, folders first, and each row with
// its own actions. A folder opens on a double click or Enter. The list dims while a folder loads.
import type { KeyboardEvent } from 'react';
import type { SftpEntry } from '../api/types';
import { useI18n } from '../i18n/loader';
import { formatSize } from '../state/sftp';
import { Icon, cx } from './primitives';

interface SftpFileListProps {
  entries: SftpEntry[];
  /** True while a folder loads, which dims the rows. */
  loading: boolean;
  canAct: boolean;
  onOpen: (entry: SftpEntry) => void;
  onDownload: (entry: SftpEntry) => void;
  onRename: (entry: SftpEntry) => void;
  onDelete: (entry: SftpEntry) => void;
}

export function SftpFileList({ entries, loading, canAct, onOpen, onDownload, onRename, onDelete }: SftpFileListProps) {
  const { t } = useI18n();
  return (
    <ul className={cx('sftp-list', loading && 'is-loading')} aria-label={t('sftp-files-label')}>
      {entries.map((entry) => (
        <EntryRow
          key={entry.path}
          entry={entry}
          canAct={canAct}
          onOpen={onOpen}
          onDownload={onDownload}
          onRename={onRename}
          onDelete={onDelete}
        />
      ))}
    </ul>
  );
}

interface EntryRowProps {
  entry: SftpEntry;
  canAct: boolean;
  onOpen: (entry: SftpEntry) => void;
  onDownload: (entry: SftpEntry) => void;
  onRename: (entry: SftpEntry) => void;
  onDelete: (entry: SftpEntry) => void;
}

/** One row: a folder opens on a double click or Enter, and each row has its own actions. */
function EntryRow({ entry, canAct, onOpen, onDownload, onRename, onDelete }: EntryRowProps) {
  const { t, locale } = useI18n();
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
