// The named confirmation for a choice that deletes an item (docs/DESIGN.md section 5.14). It names the item and says that
// every version stays in its history. Cancel is the default focus, and Delete is a danger outline (ConfirmBody). It opens
// over the review, and only its Delete calls resolveFork.
import { useI18n } from '../i18n/loader';
import { ConfirmDialog } from './ConfirmDialog';

interface ForkDeleteConfirmProps {
  /** The name of the item, as forkItemText gives it. */
  item: string;
  onCancel: () => void;
  onConfirm: () => void;
}

export function ForkDeleteConfirm({ item, onCancel, onConfirm }: ForkDeleteConfirmProps) {
  const { t } = useI18n();
  return (
    <ConfirmDialog
      id="fork-delete"
      title={t('fork-delete-title', { item })}
      body={t('fork-delete-body')}
      cancelLabel={t('action-cancel')}
      confirmLabel={t('action-delete')}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
