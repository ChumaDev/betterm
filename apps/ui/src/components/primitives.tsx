// Small shared pieces: icons, icon buttons and status dots (docs/DESIGN.md section 7).
import type { ButtonHTMLAttributes } from 'react';
import { icons, type IconName } from '../icons';

export function cx(...names: Array<string | false | null | undefined>): string {
  return names.filter(Boolean).join(' ');
}

/** An icon from the in-app set. The markup is static and comes from src/icons, which the icon check verifies. */
export function Icon({ name, className }: { name: IconName; className?: string }) {
  return (
    <span
      className={cx('icon', className)}
      aria-hidden="true"
      dangerouslySetInnerHTML={{ __html: icons[name] }}
    />
  );
}

interface IconButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> {
  icon: IconName;
  /** The accessible name. It is also the tooltip, so a pointer user sees what the control does. */
  label: string;
  /** The shortcut shown in the tooltip, when the action has one. */
  shortcut?: string;
}

export function IconButton({ icon, label, shortcut, className, type = 'button', ...rest }: IconButtonProps) {
  const title = shortcut ? `${label} (${shortcut})` : label;
  return (
    <button type={type} className={cx('icon-btn', className)} aria-label={label} title={title} {...rest}>
      <Icon name={icon} />
    </button>
  );
}

export type DotStatus = 'connecting' | 'connected' | 'closed' | 'error' | 'blocked' | 'offline' | 'activity';

/** A status dot. Color is never the only signal, so every use sits beside a text label. */
export function StatusDot({ status, className }: { status: DotStatus; className?: string }) {
  return <span className={cx('dot', `dot-${status}`, className)} aria-hidden="true" />;
}
