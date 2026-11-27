// The status bar (docs/DESIGN.md sections 4 and 9): the active session's state, the host name and the session time.
// The state is announced through a polite live region. The clock ticks in this component alone, so the rest of the
// app does not re-render each second.
import { useEffect, useState } from 'react';
import { useI18n } from '../i18n/loader';
import { formatElapsed } from '../state/time';
import type { Tab, TabStatus } from '../state/tabs';
import { Icon, StatusDot, cx, type DotStatus } from './primitives';

const DOT_FOR: Record<TabStatus, DotStatus> = {
  connecting: 'connecting',
  connected: 'connected',
  closed: 'closed',
  error: 'error',
  blocked: 'blocked',
};

interface StatusBarProps {
  tab: Tab | null;
}

export function StatusBar({ tab }: StatusBarProps) {
  const { t } = useI18n();
  const [now, setNow] = useState(() => Date.now());
  const ticking = tab?.connectedAt != null;

  useEffect(() => {
    if (!ticking) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [ticking]);

  const stateText = (() => {
    if (!tab) return t('status-no-session');
    switch (tab.status) {
      case 'connecting':
        return t('state-connecting');
      case 'connected':
        return t('state-connected');
      case 'closed':
        return t('state-closed');
      case 'error':
        return t('state-error');
      case 'blocked':
        return t('state-blocked');
    }
  })();

  return (
    <footer className="statusbar" aria-label={t('status-label')}>
      <span className={cx('st', tab && `st-${tab.status}`)}>
        <StatusDot status={tab ? DOT_FOR[tab.status] : 'offline'} />
        <span role="status" aria-live="polite">
          {stateText}
        </span>
      </span>
      {tab && <span className="st st-host">{tab.hostName}</span>}
      <span className="spacer" />
      {tab?.connectedAt != null && (
        <span className="st mono" aria-label={t('status-session-time-label')}>
          <Icon name="clock" />
          {formatElapsed(now - tab.connectedAt)}
        </span>
      )}
    </footer>
  );
}
