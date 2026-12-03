// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Dialog } from '../src/components/Dialog';
import { MenuButton } from '../src/components/Menu';

afterEach(cleanup);

/** A menu whose item opens a dialog, the way the sidebar and the SFTP panel use them. */
function MenuOpensDialog({ onClose }: { onClose?: () => void }) {
  const [open, setOpen] = useState(false);
  const close = () => {
    onClose?.();
    setOpen(false);
  };
  return (
    <>
      <MenuButton
        icon="more"
        label="More actions"
        menuLabel="More actions"
        items={[{ id: 'rename', label: 'Rename', onSelect: () => setOpen(true) }]}
      />
      {open && (
        <Dialog labelledBy="dialog-title" onClose={close}>
          <h2 id="dialog-title">Rename</h2>
          <p>Choose a new name.</p>
          <button type="button" onClick={close}>
            Cancel
          </button>
        </Dialog>
      )}
    </>
  );
}

describe('Dialog focus', () => {
  it('returns focus to the menu button that opened the dialog, not to the page body', () => {
    render(<MenuOpensDialog />);
    const trigger = screen.getByRole('button', { name: 'More actions' });
    trigger.focus();
    fireEvent.click(trigger);
    fireEvent.click(screen.getByRole('menuitem', { name: /Rename/ }));

    expect(screen.getByRole('dialog')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it('closes on Escape when the dialog surface holds focus, as after a click on plain text', () => {
    const onClose = vi.fn();
    render(
      <Dialog labelledBy="t" onClose={onClose}>
        <h2 id="t">Title</h2>
        <p>Some text</p>
        <button type="button">OK</button>
      </Dialog>,
    );
    const dialog = screen.getByRole('dialog');
    dialog.focus();
    expect(document.activeElement).toBe(dialog);

    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('wraps Shift+Tab from the surface to the last control, so focus stays in the dialog', () => {
    render(
      <Dialog labelledBy="t" onClose={() => {}}>
        <h2 id="t">Title</h2>
        <button type="button">First</button>
        <button type="button">Last</button>
      </Dialog>,
    );
    const dialog = screen.getByRole('dialog');
    dialog.focus();
    fireEvent.keyDown(dialog, { key: 'Tab', shiftKey: true });
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Last' }));
  });
});
