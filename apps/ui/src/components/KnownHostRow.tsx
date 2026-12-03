// One row of the Known hosts table (docs/DESIGN.md section 5.13). A replaced key has no reset action, because a
// connection matches only the current key. Its row keeps the old fingerprint and the date it was replaced.
import type { KnownHostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { formatSavedDate, middleTruncate } from './knownHostFormat';
import { Icon } from './primitives';

interface KnownHostRowProps {
  record: KnownHostView;
  onReset: (record: KnownHostView) => void;
  onRemove: (record: KnownHostView) => void;
}

export function KnownHostRow({ record, onReset, onRemove }: KnownHostRowProps) {
  const { t, locale } = useI18n();
  const current = record.replacedAt === null;
  return (
    <tr className={current ? undefined : 'known-replaced'}>
      <th scope="row" className="mono">
        {record.hostname}:{record.port}
        <span className="known-algorithm">{record.algorithm}</span>
      </th>
      <td className="known-fingerprint">
        <span className="mono" title={record.fingerprint}>
          {middleTruncate(record.fingerprint)}
        </span>
        <button
          type="button"
          className="btn btn-ghost btn-sm"
          aria-label={t('known-copy-fingerprint')}
          onClick={() => void navigator.clipboard?.writeText(record.fingerprint).catch(() => undefined)}
        >
          <Icon name="copy" />
        </button>
      </td>
      <td>{formatSavedDate(record.firstVerified, locale)}</td>
      <td>{formatSavedDate(record.lastUsed, locale)}</td>
      <td>
        {record.replacedAt === null
          ? t('known-status-current')
          : t('known-status-replaced', { date: formatSavedDate(record.replacedAt, locale) })}
      </td>
      <td className="known-actions">
        {current && (
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            aria-label={t('known-action-reset-for', { host: record.hostname })}
            onClick={() => onReset(record)}
          >
            {t('known-action-reset')}
          </button>
        )}
        <button
          type="button"
          className="btn btn-ghost btn-sm known-remove"
          aria-label={t('known-action-remove-for', { host: record.hostname })}
          onClick={() => onRemove(record)}
        >
          {t('known-action-remove')}
        </button>
      </td>
    </tr>
  );
}
