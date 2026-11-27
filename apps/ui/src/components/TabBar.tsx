// The session tab bar (docs/DESIGN.md sections 3 and 5.9). Each tab shows its state as a dot and a word, so color is
// never the only signal. Arrow keys move between tabs, as the WAI-ARIA tabs pattern asks.
import { useRef, type KeyboardEvent } from 'react';
import type { Tab, TabStatus } from '../state/tabs';
import { useI18n } from '../i18n/loader';
import { IconButton, StatusDot, cx, type DotStatus } from './primitives';

interface TabBarProps {
  tabs: Tab[];
  activeId: string | null;
  onActivate: (tabId: string) => void;
  onClose: (tabId: string) => void;
  onNewTab: () => void;
}

const DOT_FOR: Record<TabStatus, DotStatus> = {
  connecting: 'connecting',
  connected: 'connected',
  closed: 'closed',
  error: 'error',
  blocked: 'blocked',
};

export function TabBar({ tabs, activeId, onActivate, onClose, onNewTab }: TabBarProps) {
  const { t } = useI18n();
  const buttons = useRef(new Map<string, HTMLButtonElement>());

  const stateLabel = (status: TabStatus): string | null => {
    switch (status) {
      case 'connecting':
        return t('state-connecting');
      case 'connected':
        return null;
      case 'closed':
        return t('state-closed');
      case 'error':
        return t('state-error');
      case 'blocked':
        return t('state-blocked-tab');
    }
  };

  function handleKey(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return;
    const index = tabs.findIndex((tab) => tab.id === activeId);
    if (index === -1 || tabs.length === 0) return;
    event.preventDefault();
    const step = event.key === 'ArrowRight' ? 1 : -1;
    const next = tabs[(index + step + tabs.length) % tabs.length];
    if (!next) return;
    onActivate(next.id);
    buttons.current.get(next.id)?.focus();
  }

  return (
    <div className="tabbar">
      <div className="tabs" role="tablist" aria-label={t('tabs-label')} onKeyDown={handleKey}>
        {tabs.map((tab) => {
          const selected = tab.id === activeId;
          const label = stateLabel(tab.status);
          return (
            <div key={tab.id} className={cx('tab', selected && 'is-active')}>
              <button
                ref={(node) => {
                  if (node) buttons.current.set(tab.id, node);
                  else buttons.current.delete(tab.id);
                }}
                type="button"
                role="tab"
                id={`tab-${tab.id}`}
                aria-selected={selected}
                aria-controls="terminal-stack"
                tabIndex={selected ? 0 : -1}
                className="tab-main"
                onClick={() => onActivate(tab.id)}
              >
                <StatusDot status={DOT_FOR[tab.status]} />
                <span className="tab-name">{tab.hostName}</span>
                {tab.activity && !selected && (
                  <span className="activity" role="img" aria-label={t('tab-new-output')}>
                    <StatusDot status="activity" />
                  </span>
                )}
                {label !== null && <span className="tab-meta">{label}</span>}
              </button>
              <IconButton
                icon="close"
                label={t('tab-close-label', { host: tab.hostName })}
                className="tab-x"
                onClick={() => onClose(tab.id)}
              />
            </div>
          );
        })}
        <IconButton
          icon="plus"
          label={t('action-new-tab')}
          shortcut={t('shortcut-new-tab')}
          className="tab-new"
          onClick={onNewTab}
        />
      </div>
    </div>
  );
}
