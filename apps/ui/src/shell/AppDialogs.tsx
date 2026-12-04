// The dialogs the shell shows, one at a time, and the command palette. Each dialog's component lives in src/components.
// This file picks the open dialog and wires its callbacks to the shell's actions.
import { AddHostDialog } from '../components/AddHostDialog';
import { CommandPalette } from '../components/CommandPalette';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { ForkReviewDialog } from '../components/ForkReviewDialog';
import { HostKeyDialog } from '../components/HostKeyDialog';
import { HostPickerDialog } from '../components/HostPickerDialog';
import { ImportResultDialog } from '../components/ImportResultDialog';
import { QuickConnectDialog } from '../components/QuickConnectDialog';
import type { ConnectionActions } from './useConnectionActions';
import type { HostActions } from './useHostActions';
import type { PaletteActions } from './usePalette';
import type { ShellState } from './types';
import type { TabActions } from './useTabActions';

interface AppDialogsProps {
  shell: ShellState;
  tabs: TabActions;
  hostActions: HostActions;
  connections: ConnectionActions;
  palette: PaletteActions;
}

export function AppDialogs({ shell, tabs, hostActions, connections, palette }: AppDialogsProps) {
  const { dialog, setDialog, hosts, paletteOpen, setPaletteOpen, t, forksChanged } = shell;
  const groups = [...new Set(hosts.map((host) => host.group).filter((group): group is string => !!group))];

  return (
    <>
      {dialog?.kind === 'add-host' && (
        <AddHostDialog
          presetName={dialog.presetName}
          groups={groups}
          onCreated={hostActions.hostSaved}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'edit-host' && (
        <AddHostDialog
          presetName=""
          groups={groups}
          editing={dialog.host}
          onCreated={hostActions.hostSaved}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'import-result' && (
        <ImportResultDialog result={dialog.result} onClose={() => setDialog(null)} />
      )}
      {dialog?.kind === 'host-key-unknown' && (
        <HostKeyDialog
          mode="unknown"
          host={dialog.host.name}
          address={`${dialog.host.hostname}:${dialog.host.port}`}
          fingerprint={dialog.fingerprint}
          onTrust={() => connections.trustAndConnect(dialog)}
          onClose={() => {
            setDialog(null);
            tabs.closeTab(dialog.tabId);
          }}
        />
      )}
      {dialog?.kind === 'host-key-changed' && (
        <HostKeyDialog
          mode="changed"
          host={dialog.host.name}
          address={`${dialog.host.hostname}:${dialog.host.port}`}
          fingerprint={dialog.fingerprint}
          onReview={connections.reviewKnownHosts}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'remove-host' && (
        <ConfirmDialog
          id="remove-host"
          title={t('remove-host-title', { host: dialog.host.name })}
          body={t('remove-host-body')}
          cancelLabel={t('action-cancel')}
          confirmLabel={t('action-remove-host')}
          onCancel={() => setDialog(null)}
          onConfirm={() => void hostActions.removeHost(dialog.host)}
        />
      )}
      {dialog?.kind === 'host-picker' && (
        <HostPickerDialog
          hosts={hosts}
          onPick={(host) => {
            setDialog(null);
            connections.openHost(host);
          }}
          onNewHost={() => setDialog({ kind: 'add-host', presetName: '' })}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'fork-review' && (
        <ForkReviewDialog onClose={() => setDialog(null)} onChanged={forksChanged} />
      )}
      {dialog?.kind === 'quick-connect' && (
        <QuickConnectDialog
          initial={dialog.initial}
          onConnect={(target, password) => void connections.quickConnect(target, password, dialog.replaceTabId)}
          onClose={() => setDialog(null)}
        />
      )}

      {paletteOpen && (
        <CommandPalette
          items={palette.paletteItems}
          onRun={(item) => palette.runPaletteItem(item)}
          onClose={() => setPaletteOpen(false)}
        />
      )}
    </>
  );
}
