// The label section of the host form: the group, and the tags typed into a chip input. The tag draft is state that
// AddHostDialog owns, so it survives the discard prompt. This section renders it and reports changes through the props.
import type { KeyboardEvent } from 'react';
import { addTag } from '../state/hostForm';
import { Icon } from './primitives';
import type { HostFieldProps } from './AddHostFieldParts';

interface AddHostLabelFieldsProps {
  fields: HostFieldProps;
  /** The groups already in use, offered as suggestions for the group field. */
  groups: string[];
  tagDraft: string;
  setTagDraft: (draft: string) => void;
}

export function AddHostLabelFields({ fields, groups, tagDraft, setTagDraft }: AddHostLabelFieldsProps) {
  const { t, form, update, ids, fieldId, hintId } = fields;

  /** Enter turns the draft into a tag. Backspace on an empty draft removes the last tag. */
  function handleTagKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter') {
      event.preventDefault();
      update('tags', addTag(form.tags, tagDraft));
      setTagDraft('');
    } else if (event.key === 'Backspace' && tagDraft === '' && form.tags.length > 0) {
      update('tags', form.tags.slice(0, -1));
    }
  }

  return (
    <>
      <div className="field">
        <label htmlFor={fieldId('group')}>{t('field-group')}</label>
        <input
          id={fieldId('group')}
          value={form.group}
          onChange={(event) => update('group', event.target.value)}
          list={`${ids}-groups`}
          aria-describedby={hintId('group')}
          autoComplete="off"
        />
        <datalist id={`${ids}-groups`}>
          {groups.map((group) => (
            <option key={group} value={group} />
          ))}
        </datalist>
        <p id={hintId('group')} className="field-hint">
          {t('field-group-hint')}
        </p>
      </div>

      <div className="field">
        <label htmlFor={fieldId('tags')}>{t('field-tags')}</label>
        <div className="chip-input">
          {form.tags.map((tag) => (
            <span key={tag} className="chip">
              {tag}
              <button
                type="button"
                className="chip-remove"
                aria-label={t('tag-remove', { tag })}
                onClick={() => update('tags', form.tags.filter((item) => item !== tag))}
              >
                <Icon name="close" />
              </button>
            </span>
          ))}
          <input
            id={fieldId('tags')}
            className="chip-draft"
            value={tagDraft}
            onChange={(event) => setTagDraft(event.target.value)}
            onKeyDown={handleTagKey}
            aria-describedby={hintId('tags')}
            autoComplete="off"
          />
        </div>
        <p id={hintId('tags')} className="field-hint">
          {t('field-tags-hint')}
        </p>
      </div>
    </>
  );
}
