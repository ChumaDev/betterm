// A named confirmation for a decision that discards something (docs/DESIGN.md sections 5.5, 5.10 and 5.13). Cancel is
// the default focus. The confirm button is an outline in the danger color, never a filled one.
import type { ReactNode } from 'react';
import { Dialog } from './Dialog';

interface ConfirmBodyProps {
  titleId: string;
  title: string;
  body: ReactNode;
  cancelLabel: string;
  confirmLabel: string;
  onCancel: () => void;
  onConfirm: () => void;
  /** Defaults to true. Set to false for a confirmation that does not discard anything. */
  danger?: boolean;
}

export function ConfirmBody({
  titleId,
  title,
  body,
  cancelLabel,
  confirmLabel,
  onCancel,
  onConfirm,
  danger = true,
}: ConfirmBodyProps) {
  return (
    <>
      <div className="dialog-body">
        <h2 id={titleId} className="dialog-title">
          {title}
        </h2>
        <p className="muted">{body}</p>
      </div>
      <div className="dialog-actions">
        <button type="button" className="btn btn-ghost" autoFocus data-initial-focus onClick={onCancel}>
          {cancelLabel}
        </button>
        <button type="button" className={danger ? 'btn btn-danger' : 'btn btn-primary'} onClick={onConfirm}>
          {confirmLabel}
        </button>
      </div>
    </>
  );
}

interface ConfirmDialogProps extends Omit<ConfirmBodyProps, 'titleId'> {
  id: string;
}

export function ConfirmDialog({ id, onCancel, ...rest }: ConfirmDialogProps) {
  const titleId = `${id}-title`;
  return (
    <Dialog labelledBy={titleId} onClose={onCancel}>
      <ConfirmBody titleId={titleId} onCancel={onCancel} {...rest} />
    </Dialog>
  );
}
