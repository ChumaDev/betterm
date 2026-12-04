// A modal surface with a focus trap, Escape handling and focus restore (docs/DESIGN.md sections 5.7, 5.11 and 9).
// The element marked data-initial-focus receives focus on open. Dialogs put the safe action there (Cancel, Close).
import { useEffect, useRef, type KeyboardEvent, type ReactNode } from 'react';
import { cx } from './primitives';

/** `wide` holds two or more columns side by side, such as the conflict review. */
export type DialogVariant = 'center' | 'panel' | 'palette' | 'wide';

interface DialogProps {
  labelledBy: string;
  onClose: () => void;
  variant?: DialogVariant;
  /** False for a blocking decision. Escape and a click on the scrim then do nothing. */
  dismissible?: boolean;
  children: ReactNode;
}

const FOCUSABLE = [
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  'a[href]',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

function focusable(container: HTMLElement): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => !el.hasAttribute('hidden'));
}

export function Dialog({ labelledBy, onClose, variant = 'center', dismissible = true, children }: DialogProps) {
  const surface = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const container = surface.current;
    const initial = container?.querySelector<HTMLElement>('[data-initial-focus]') ?? (container ? focusable(container)[0] : undefined);
    initial?.focus();
    return () => {
      if (previous && previous.isConnected) previous.focus();
    };
  }, []);

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === 'Escape') {
      if (!dismissible) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
      return;
    }
    if (event.key !== 'Tab' || !surface.current) return;
    const items = focusable(surface.current);
    const first = items[0];
    const last = items[items.length - 1];
    if (!first || !last) {
      event.preventDefault();
      return;
    }
    const active = document.activeElement;
    // The surface itself holds focus after a click on plain text inside the dialog, so Shift+Tab from it wraps too.
    if (event.shiftKey && (active === first || active === surface.current || !surface.current.contains(active))) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && (active === last || !surface.current.contains(active))) {
      event.preventDefault();
      first.focus();
    }
  }

  return (
    <div
      className={cx('scrim', variant === 'panel' && 'scrim-panel')}
      onMouseDown={dismissible ? onClose : undefined}
    >
      <div
        ref={surface}
        role="dialog"
        aria-modal="true"
        aria-labelledby={labelledBy}
        // Focusable without a tab stop: a click on plain text moves focus here instead of to the page, so Escape reaches
        // handleKeyDown.
        tabIndex={-1}
        className={cx('dialog', `dialog-${variant}`)}
        onKeyDown={handleKeyDown}
        onMouseDown={(event) => event.stopPropagation()}
      >
        {children}
      </div>
    </div>
  );
}
