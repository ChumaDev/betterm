// A menu of actions (docs/DESIGN.md sections 5.1 and 5.9). It opens from a button or at a pointer position. The arrow
// keys move between the enabled items, Home and End jump to the ends, Enter or Space runs an item, and Escape or Tab
// closes the menu. A disabled item stays in the list with a tag that says when it arrives. The menu is fixed on the
// screen, so a sidebar or a scrolling list cannot clip it.
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import type { IconName } from '../icons';
import { Icon, cx } from './primitives';

export interface MenuItem {
  id: string;
  label: string;
  /** The shortcut shown after the label, when the action has one. */
  shortcut?: string | null;
  /** A short tag such as Planned (M1). Shown beside the label, for disabled items. */
  tag?: string;
  disabled?: boolean;
  /** Set on a destructive item. The label is shown in the danger color. */
  danger?: boolean;
  onSelect: () => void;
}

/** Where the menu sits on screen, in pixels from the viewport edges. `right` anchors the menu to a right edge. */
export interface MenuPlacement {
  top: number;
  left?: number;
  right?: number;
}

interface MenuProps {
  label: string;
  items: readonly MenuItem[];
  placement: MenuPlacement;
  /** An element a press on should not close the menu, such as the button that opened it. */
  except?: HTMLElement | null;
  /** Called when the menu closes. True means focus should return to the opener, which is false after an item ran. */
  onClose: (restoreFocus: boolean) => void;
}

const ITEM_SELECTOR = '[role="menuitem"]:not([disabled])';

export function Menu({ label, items, placement, except, onClose }: MenuProps) {
  const list = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  useEffect(() => {
    list.current?.querySelector<HTMLButtonElement>(ITEM_SELECTOR)?.focus();
    const onPointer = (event: MouseEvent) => {
      const target = event.target as Node;
      if (list.current?.contains(target) || (except && except.contains(target))) return;
      closeRef.current(false);
    };
    document.addEventListener('mousedown', onPointer);
    return () => document.removeEventListener('mousedown', onPointer);
  }, [except]);

  function enabledItems(): HTMLButtonElement[] {
    return [...(list.current?.querySelectorAll<HTMLButtonElement>(ITEM_SELECTOR) ?? [])];
  }

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      event.stopPropagation();
      onClose(true);
      return;
    }
    const enabled = enabledItems();
    if (enabled.length === 0) return;
    const index = enabled.indexOf(document.activeElement as HTMLButtonElement);
    let next: number | null = null;
    if (event.key === 'ArrowDown') next = index === -1 ? 0 : (index + 1) % enabled.length;
    else if (event.key === 'ArrowUp') next = index <= 0 ? enabled.length - 1 : index - 1;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = enabled.length - 1;
    if (next !== null) {
      event.preventDefault();
      enabled[next]?.focus();
    }
  }

  function run(item: MenuItem) {
    // The opener takes focus before the action runs. A dialog the action opens reads the focused element when it
    // mounts, and this menu item is gone by then, so without this its focus restore would land on the page body.
    if (except?.isConnected) except.focus();
    item.onSelect();
    onClose(false);
  }

  // A menu taller than the room below it scrolls instead of running off the bottom of the window.
  const style = {
    top: placement.top,
    left: placement.left,
    right: placement.right,
    maxHeight: Math.max(120, window.innerHeight - placement.top - 12),
  };

  return (
    <div
      ref={list}
      role="menu"
      aria-label={label}
      className="menu"
      style={style}
      onKeyDown={handleKeyDown}
      onContextMenu={(event) => {
        // A right click inside the menu must not reach the row it belongs to, which would open the menu again.
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      {items.map((item) => (
        <button
          key={item.id}
          type="button"
          role="menuitem"
          disabled={item.disabled}
          className={cx('menu-item', item.danger && 'is-danger')}
          onClick={() => run(item)}
        >
          <span className="menu-label">{item.label}</span>
          {item.tag !== undefined && <span className="tag">{item.tag}</span>}
          {item.shortcut ? <kbd className="menu-shortcut">{item.shortcut}</kbd> : null}
        </button>
      ))}
    </div>
  );
}

interface MenuButtonProps {
  icon: IconName;
  /** The accessible name and the tooltip of the button. */
  label: string;
  /** The name of the menu the button opens. */
  menuLabel: string;
  items: readonly MenuItem[];
  className?: string;
  /** Optional text shown beside the icon, for a labelled button. */
  children?: ReactNode;
  disabled?: boolean;
}

/** A button that opens a menu below itself, aligned to its right edge. Focus returns to it when the menu closes. */
export function MenuButton({ icon, label, menuLabel, items, className, children, disabled }: MenuButtonProps) {
  const button = useRef<HTMLButtonElement>(null);
  const [placement, setPlacement] = useState<MenuPlacement | null>(null);

  function toggle() {
    if (placement !== null) {
      setPlacement(null);
      return;
    }
    const rect = button.current?.getBoundingClientRect();
    if (!rect) return;
    setPlacement({ top: rect.bottom + 4, right: window.innerWidth - rect.right });
  }

  return (
    <>
      <button
        ref={button}
        type="button"
        className={cx('menu-trigger', className)}
        aria-haspopup="menu"
        aria-expanded={placement !== null}
        aria-label={label}
        title={label}
        disabled={disabled}
        onClick={toggle}
      >
        <Icon name={icon} />
        {children}
      </button>
      {placement !== null && (
        <Menu
          label={menuLabel}
          items={items}
          placement={placement}
          except={button.current}
          onClose={(restoreFocus) => {
            setPlacement(null);
            if (restoreFocus) button.current?.focus();
          }}
        />
      )}
    </>
  );
}
