// @vitest-environment jsdom
// The SFTP side panel: opening it for the active tab, folders, the breadcrumb, file operations with their confirmations,
// the browser fallback for upload and download, failure lines, the host-key flow, and the Ctrl Shift M toggle.
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../src/App';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend, MOCK_SFTP_HOME, type SftpCall } from '../src/api/mock';
import type { BettermApi, HostView } from '../src/api/types';
import { SftpPanel } from '../src/components/SftpPanel';
import { DEMO_HOSTS } from './helpers/fixtures';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

afterEach(() => {
  cleanup();
});

const apiHost = DEMO_HOSTS[0] as HostView;
const piNas = DEMO_HOSTS[1] as HostView;

function recordingBackend(overrides: Partial<BettermApi> = {}): { api: BettermApi; calls: SftpCall[] } {
  const calls: SftpCall[] = [];
  const base = createMockBackend({ latencyMs: 0, sftpCalls: calls });
  return { api: { ...base, ...overrides }, calls };
}

/** Connects api-01 in a tab, then opens its SFTP panel from the terminal header. */
async function openPanelForApi01(api: BettermApi): Promise<HTMLElement> {
  render(withProviders(api, <App />));
  fireEvent.click(await screen.findByText('api-01'));
  await screen.findByRole('tab', { name: /api-01/ });
  fireEvent.click(screen.getByRole('button', { name: 'SFTP panel' }));
  return screen.findByRole('complementary', { name: 'SFTP panel for api-01' });
}

/** The names of the rows in the panel's list, in the order they show. */
function rowNames(panel: HTMLElement): string[] {
  return [...panel.querySelectorAll('.sftp-name-text')].map((node) => node.textContent ?? '');
}

describe('SFTP panel', () => {
  it('opens for the active tab, lists the home folder with folders first, and shows the path', async () => {
    const { api } = recordingBackend();
    const panel = await openPanelForApi01(api);
    expect(await within(panel).findByText('README.md')).toBeTruthy();
    expect(rowNames(panel)).toEqual(['app', 'backups', 'logs', 'README.md']);
    expect(within(panel).getByRole('navigation', { name: 'Folder path' }).textContent).toContain('deploy');
    expect(within(panel).getByRole('button', { name: 'deploy' }).getAttribute('aria-current')).toBe('page');
    expect(MOCK_SFTP_HOME).toBe('/home/deploy');
  });

  it('enters a folder on double click, follows the breadcrumb back, and the Parent button goes up one folder', async () => {
    const { api } = recordingBackend();
    const panel = await openPanelForApi01(api);
    await within(panel).findByText('README.md');

    fireEvent.doubleClick(within(panel).getByText('app'));
    expect(await within(panel).findByText('config.yml')).toBeTruthy();
    expect(within(panel).getByRole('button', { name: 'app' }).getAttribute('aria-current')).toBe('page');

    fireEvent.click(within(panel).getByRole('button', { name: 'Parent' }));
    expect(await within(panel).findByText('README.md')).toBeTruthy();
    expect(within(panel).getByRole('button', { name: 'deploy' }).getAttribute('aria-current')).toBe('page');

    fireEvent.doubleClick(within(panel).getByText('logs'));
    expect(await within(panel).findByText('service.log')).toBeTruthy();
    // The breadcrumb of /home/deploy/logs is /, home, deploy, logs, so the deploy crumb is the home folder.
    fireEvent.click(within(panel).getByRole('button', { name: 'deploy' }));
    expect(await within(panel).findByText('README.md')).toBeTruthy();
  });

  it('creates a folder from the New folder dialog, and refuses a name with a slash', async () => {
    const { api } = recordingBackend();
    const panel = await openPanelForApi01(api);
    await within(panel).findByText('README.md');

    fireEvent.click(within(panel).getByRole('button', { name: 'New folder' }));
    const dialog = await screen.findByRole('dialog', { name: 'New folder' });
    fireEvent.change(within(dialog).getByLabelText('Name'), { target: { value: 'a/b' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Create folder' }));
    expect(within(dialog).getByText('That name or path is not valid. Remove any slash from the name, then try again.')).toBeTruthy();

    fireEvent.change(within(dialog).getByLabelText('Name'), { target: { value: 'releases' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Create folder' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'New folder' })).toBeNull());
    expect(await within(panel).findByText('releases')).toBeTruthy();
  });

  it('deletes a folder only after the named confirmation, and cancel keeps it', async () => {
    const { api } = recordingBackend();
    const panel = await openPanelForApi01(api);
    await within(panel).findByText('backups');

    const row = within(panel).getByText('backups').closest('li') as HTMLElement;
    fireEvent.click(within(row).getByRole('button', { name: 'Delete' }));
    const dialog = await screen.findByRole('dialog', { name: 'Delete backups?' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(rowNames(panel)).toContain('backups');

    fireEvent.click(within(row).getByRole('button', { name: 'Delete' }));
    fireEvent.click(within(await screen.findByRole('dialog', { name: 'Delete backups?' })).getByRole('button', { name: 'Delete' }));
    await waitFor(() => expect(rowNames(panel)).not.toContain('backups'));
  });

  it('uploads and downloads through the browser fallback, which uses a fixed file name and records the call', async () => {
    const { api, calls } = recordingBackend();
    const panel = await openPanelForApi01(api);
    await within(panel).findByText('README.md');

    fireEvent.click(within(panel).getByRole('button', { name: 'Upload' }));
    expect(await within(panel).findByText('sample-upload.txt')).toBeTruthy();
    expect(calls).toContainEqual({
      op: 'upload',
      path: `${MOCK_SFTP_HOME}/sample-upload.txt`,
      localPath: 'sample-upload.txt',
    });

    const readme = within(panel).getByText('README.md').closest('li') as HTMLElement;
    fireEvent.click(within(readme).getByRole('button', { name: 'Download' }));
    await waitFor(() =>
      expect(calls).toContainEqual({ op: 'download', path: `${MOCK_SFTP_HOME}/README.md`, localPath: 'sample-download.txt' }),
    );
  });

  it('shows the translated failure line when a listing is refused, and keeps the breadcrumb on a readable folder', async () => {
    const { api } = recordingBackend({
      sftpList: () => Promise.reject(new CoreErrorException('permission-denied', null)),
    });
    const panel = await openPanelForApi01(api);
    const alert = await within(panel).findByRole('alert');
    expect(alert.textContent).toContain('The server does not allow this for your account. Choose another folder.');
    expect(within(panel).queryByRole('navigation', { name: 'Folder path' })).toBeNull();
  });

  it('closes the panel with its close button, and the session closes with it', async () => {
    const { api, calls } = recordingBackend();
    const panel = await openPanelForApi01(api);
    await within(panel).findByText('README.md');

    fireEvent.click(within(panel).getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('complementary', { name: 'SFTP panel for api-01' })).toBeNull());
    await waitFor(() => expect(calls.some((call) => call.op === 'close')).toBe(true));
    expect(screen.getByRole('button', { name: 'SFTP panel' }).getAttribute('aria-pressed')).toBe('false');
  });

  it('keeps Ctrl Shift M from closing the panel while one of its dialogs is open', async () => {
    const { api } = recordingBackend();
    const panel = await openPanelForApi01(api);
    await within(panel).findByText('README.md');
    fireEvent.click(within(panel).getByRole('button', { name: 'New folder' }));
    await screen.findByRole('dialog', { name: 'New folder' });
    fireEvent.keyDown(document.body, { key: 'M', ctrlKey: true, shiftKey: true });
    expect(screen.getByRole('complementary', { name: 'SFTP panel for api-01' })).toBeTruthy();
    expect(screen.getByRole('dialog', { name: 'New folder' })).toBeTruthy();
  });

  it('toggles the panel for the active tab with Ctrl Shift M', async () => {
    const { api } = recordingBackend();
    render(withProviders(api, <App />));
    fireEvent.click(await screen.findByText('api-01'));
    await screen.findByRole('tab', { name: /api-01/ });

    fireEvent.keyDown(document.body, { key: 'M', ctrlKey: true, shiftKey: true });
    expect(await screen.findByRole('complementary', { name: 'SFTP panel for api-01' })).toBeTruthy();
    fireEvent.keyDown(document.body, { key: 'M', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(screen.queryByRole('complementary', { name: 'SFTP panel for api-01' })).toBeNull());
  });
});

describe('SFTP panel host-key flow', () => {
  it('asks to trust an unknown host key, and lists the folder once the user trusts it', async () => {
    const { api } = recordingBackend();
    render(withProviders(api, <SftpPanel host={piNas} onClose={vi.fn()} />));
    const prompt = await screen.findByRole('dialog', { name: 'Verify the host key for pi-nas.' });
    fireEvent.click(within(prompt).getByRole('button', { name: 'Trust and connect' }));
    expect(await screen.findByText('README.md')).toBeTruthy();
  });

  it('blocks a changed host key, with no trust action', async () => {
    const { api } = recordingBackend({ ...createMockBackend({ latencyMs: 0, changedKeyHostIds: ['demo-api-01'] }) });
    const onClose = vi.fn();
    render(withProviders(api, <SftpPanel host={apiHost} onClose={onClose} />));
    const block = await screen.findByRole('dialog', { name: 'Host key changed for api-01.' });
    expect(within(block).queryByRole('button', { name: 'Trust and connect' })).toBeNull();
    fireEvent.click(within(block).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
