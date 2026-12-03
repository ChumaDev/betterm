// One host in the sidebar list: its button, and its menu of actions from the more button or a right click.
import { useRef, useState } from 'react';
import type { HostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { hostAddress } from '../state/hosts';
import { Menu, type MenuItem, type MenuPlacement } from './Menu';
import { Icon, StatusDot, cx, type DotStatus } from './primitives';

const HOST_STATUS_KEY: Record<DotStatus, 'host-status-connected' | 'host-status-blocked' | 'host-status-offline'> = {
  connected: 'host-status-connected',
  blocked: 'host-status-blocked',
  connecting: 'host-status-offline',
  closed: 'host-status-offline',
  error: 'host-status-offline',
  offline: 'host-status-offline',
  activity: 'host-status-offline',
};

interface HostRowProps {
  host: HostView;
  status: DotStatus;
  active: boolean;
  onConnect: (host: HostView) => void;
  onQuickConnect: () => void;
  onEdit: (host: HostView) => void;
  onRemove: (host: HostView) => void;
}

export function HostRow({ host, status, active, onConnect, onQuickConnect, onEdit, onRemove }: HostRowProps) {
  const { t } = useI18n();
  const more = useRef<HTMLButtonElement>(null);
  const [menu, setMenu] = useState<MenuPlacement | null>(null);
  const address = hostAddress(host);

  const items: MenuItem[] = [
    { id: 'connect', label: t('action-connect'), onSelect: () => onConnect(host) },
    { id: 'quick-connect', label: t('action-quick-connect'), onSelect: onQuickConnect },
    { id: 'edit', label: t('action-edit-host'), onSelect: () => onEdit(host) },
    { id: 'remove', label: t('action-remove-host'), danger: true, onSelect: () => onRemove(host) },
  ];

  function toggleFromButton() {
    if (menu !== null) {
      setMenu(null);
      return;
    }
    const rect = more.current?.getBoundingClientRect();
    if (rect) setMenu({ top: rect.bottom + 4, right: window.innerWidth - rect.right });
  }

  return (
    <li
      className="host-row"
      onContextMenu={(event) => {
        event.preventDefault();
        setMenu({ top: event.clientY, left: event.clientX });
      }}
    >
      <button
        type="button"
        className={cx('host', active && 'is-active')}
        onClick={() => onConnect(host)}
        title={`${host.name}, ${address}`}
      >
        <StatusDot status={status} />
        <span className="host-text">
          <span className="host-name">{host.name}</span>
          <span className="host-addr mono">{address}</span>
        </span>
        <span className="sr-only">{t(HOST_STATUS_KEY[status])}</span>
      </button>
      <button
        ref={more}
        type="button"
        className="icon-btn host-more"
        aria-label={t('host-more-label', { host: host.name })}
        aria-haspopup="menu"
        aria-expanded={menu !== null}
        title={t('host-more-label', { host: host.name })}
        onClick={toggleFromButton}
      >
        <Icon name="more" />
      </button>
      {menu !== null && (
        <Menu
          label={t('host-more-label', { host: host.name })}
          items={items}
          placement={menu}
          except={more.current}
          onClose={(restoreFocus) => {
            setMenu(null);
            if (restoreFocus) more.current?.focus();
          }}
        />
      )}
    </li>
  );
}
