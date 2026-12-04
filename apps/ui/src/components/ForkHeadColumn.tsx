// One version of a forked item, one column of the conflict review (docs/DESIGN.md section 5.14). Its field names and values
// are words in the language of the app. A secret field is named and reads "stored, not shown": the review holds no secret
// value, so none is drawn. The button takes this version. Content gets "Use this version". A deletion gets "Delete", a
// danger outline that the dialog confirms before it is written.
import { useId } from 'react';
import type { ForkHeadView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { forkFieldText, forkValueText } from './forkMessages';

interface ForkHeadColumnProps {
  head: ForkHeadView;
  /** The position of the version in the review, from 1. */
  index: number;
  /** True while a choice is being written, so no second choice can start. */
  busy: boolean;
  /** Called with the head id. The dialog confirms a deletion before it writes it. */
  onChoose: (headId: string) => void;
}

export function ForkHeadColumn({ head, index, busy, onChoose }: ForkHeadColumnProps) {
  const { t } = useI18n();
  const titleId = useId();
  return (
    <section className="fork-head" aria-labelledby={titleId}>
      <h3 id={titleId} className="fork-head-title">
        {t('fork-version', { index: String(index) })}
      </h3>
      {head.deleted ? (
        <p className="muted">{t('fork-deleted')}</p>
      ) : (
        <dl className="fork-fields">
          {head.fields.map((field) => (
            <div key={field.name} className="fork-field">
              <dt>{forkFieldText(t, field.name)}</dt>
              <dd>{forkValueText(t, field.name, field.value)}</dd>
            </div>
          ))}
          {head.secretFields.map((name) => (
            <div key={name} className="fork-field">
              <dt>{forkFieldText(t, name)}</dt>
              <dd className="muted">{t('fork-field-secret')}</dd>
            </div>
          ))}
        </dl>
      )}
      {head.deleted ? (
        <button type="button" className="btn btn-danger btn-sm fork-use" disabled={busy} onClick={() => onChoose(head.headId)}>
          {t('action-delete')}
        </button>
      ) : (
        <button type="button" className="btn btn-primary btn-sm fork-use" disabled={busy} onClick={() => onChoose(head.headId)}>
          {t('fork-use')}
        </button>
      )}
    </section>
  );
}
