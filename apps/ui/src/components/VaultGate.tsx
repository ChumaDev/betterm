// The first screen. It asks the backend for the vault status and shows the matching screen: Create when no vault exists,
// Unlock when the vault is locked, and the app shell when it is open (docs/DESIGN.md sections 5.2 to 5.4). The app shell
// mounts only while the vault is unlocked. A lock therefore unmounts it, and the hosts, the tabs and the session output
// leave memory with it.
import { useCallback, useEffect, useState } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { App } from '../App';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { ACTIVITY_INTERVAL_MS, throttle } from '../state/activity';
import { firstScreenFor } from '../state/vault';
import { Icon } from './primitives';
import { JoinFromFolderScreen } from './JoinFromFolderScreen';
import { CreateVault, RestoreVault, UnlockVault, VaultShell } from './VaultScreens';

type Phase =
  | { kind: 'checking' }
  | { kind: 'failed'; code: string }
  | { kind: 'create' }
  | { kind: 'join' }
  | { kind: 'restore-folder' }
  | { kind: 'unlock' }
  | { kind: 'restore' }
  | { kind: 'app' };

export function VaultGate() {
  const api = useApi();
  const { t } = useI18n();
  const [phase, setPhase] = useState<Phase>({ kind: 'checking' });
  const [attempt, setAttempt] = useState(0);

  // The status is read on start and again on each retry. A stale answer is ignored once the effect has been cleaned up.
  useEffect(() => {
    let active = true;
    api.vaultStatus().then(
      (status) => {
        if (active) setPhase({ kind: firstScreenFor(status) });
      },
      (thrown: unknown) => {
        if (active) setPhase({ kind: 'failed', code: toCoreError(thrown).code });
      },
    );
    return () => {
      active = false;
    };
  }, [api, attempt]);

  // While the app shell is open, input restarts the auto-lock count in the shell. The reports are throttled, so a key held
  // down sends one per interval. A lock from the shell moves the gate to the unlock screen, as a manual lock does.
  const appOpen = phase.kind === 'app';
  useEffect(() => {
    if (!appOpen) return;
    const report = throttle(() => {
      void api.reportActivity().catch(() => undefined);
    }, ACTIVITY_INTERVAL_MS);
    const inputs = ['pointerdown', 'keydown'] as const;
    for (const name of inputs) window.addEventListener(name, report, { passive: true });
    const stopListening = api.onVaultLocked(() => setPhase({ kind: 'unlock' }));
    return () => {
      for (const name of inputs) window.removeEventListener(name, report);
      stopListening();
    };
  }, [api, appOpen]);

  const unlocked = () => setPhase({ kind: 'app' });
  // Reads the status again. It moves the gate to whichever screen the vault now calls for.
  const recheck = () => {
    setPhase({ kind: 'checking' });
    setAttempt((count) => count + 1);
  };

  // The lock resolves only after the backend has locked. The app shell reports a failure itself and stays open.
  const lock = useCallback(async () => {
    await api.lockVault();
    setPhase({ kind: 'unlock' });
  }, [api]);

  switch (phase.kind) {
    case 'checking':
      return <div className="vault-screen" aria-busy="true" />;
    case 'failed':
      return (
        <VaultShell>
          <h1 className="vault-title">{t('app-name')}</h1>
          <div className="banner banner-danger vault-banner" role="alert">
            <Icon name="alert" className="banner-icon" />
            <p>{failureText(t, phase.code, '')}</p>
          </div>
          <button type="button" className="btn btn-primary" onClick={recheck}>
            {t('action-retry')}
          </button>
        </VaultShell>
      );
    case 'create':
      return (
        <CreateVault
          onDone={unlocked}
          onStatusChanged={recheck}
          onJoin={() => setPhase({ kind: 'join' })}
        />
      );
    case 'join':
      return (
        <JoinFromFolderScreen
          mode="join"
          onDone={unlocked}
          onBack={() => setPhase({ kind: 'create' })}
          onStatusChanged={recheck}
        />
      );
    case 'unlock':
      return (
        <UnlockVault
          onUnlocked={unlocked}
          onRestore={() => setPhase({ kind: 'restore' })}
          onStatusChanged={recheck}
        />
      );
    case 'restore':
      return (
        <RestoreVault
          onRestored={unlocked}
          onBack={() => setPhase({ kind: 'unlock' })}
          onRestoreFromFolder={() => setPhase({ kind: 'restore-folder' })}
          onStatusChanged={recheck}
        />
      );
    case 'restore-folder':
      return (
        <JoinFromFolderScreen
          mode="restore"
          onDone={unlocked}
          onBack={() => setPhase({ kind: 'restore' })}
          onStatusChanged={recheck}
        />
      );
    case 'app':
      return <App onLock={lock} />;
  }
}
