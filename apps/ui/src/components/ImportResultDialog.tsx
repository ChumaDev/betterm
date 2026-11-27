// The result of an import from the OpenSSH config (docs/DESIGN.md section 5.6). It says how many hosts were added and
// lists each entry that was skipped, with the reason in words. The aliases are data, so they show in mono and never
// in a translated sentence.
import { useId } from 'react';
import type { ImportResult } from '../api/types';
import { skipReasonText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { Dialog } from './Dialog';

interface ImportResultDialogProps {
  result: ImportResult;
  onClose: () => void;
}

export function ImportResultDialog({ result, onClose }: ImportResultDialogProps) {
  const { t } = useI18n();
  const ids = useId();
  const headingId = `${ids}-title`;
  const skippedHeadingId = `${ids}-skipped`;

  return (
    <Dialog labelledBy={headingId} onClose={onClose} variant="center">
      <div className="dialog-body">
        <h2 id={headingId} className="dialog-title">
          {t('import-result-title')}
        </h2>
        <p className="import-summary" role="status">
          {result.imported.length === 0 ? t('import-none') : t('import-added', { count: result.imported.length })}
        </p>

        {result.skipped.length > 0 && (
          <section aria-labelledby={skippedHeadingId} className="import-skipped-section">
            <h3 id={skippedHeadingId} className="import-subhead">
              {t('import-skipped-heading')}
            </h3>
            <ul className="import-skipped">
              {result.skipped.map((entry, index) => (
                <li key={`${entry.alias}-${index}`} className="import-skipped-item">
                  <span className="mono import-alias">{entry.alias}</span>
                  <span className="muted small">{skipReasonText(t, entry.reason)}</span>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
      <div className="dialog-actions">
        <button type="button" className="btn btn-primary" data-initial-focus onClick={onClose}>
          {t('action-close')}
        </button>
      </div>
    </Dialog>
  );
}
