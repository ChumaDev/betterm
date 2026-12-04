// @vitest-environment jsdom
// The conflict review (docs/DESIGN.md section 5.14): the banner that counts the forks, the dialog that shows each version
// side by side with secret fields named and never valued, the choice that calls resolveFork with the versions the user
// was shown, the answer for a choice made on versions that changed, the named confirmation for a deleted version, and the
// load that fails so that no choice names the item shown before.
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../src/App';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend, MOCK_VAULT_PASSWORD, type MockForkSeed } from '../src/api/mock';
import type { BettermApi } from '../src/api/types';
import { ForkReviewDialog } from '../src/components/ForkReviewDialog';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

afterEach(() => {
  cleanup();
});

const ITEM = '6f1c2d3e-0000-4000-8000-000000000001';
const OTHER_ITEM = '6f1c2d3e-0000-4000-8000-000000000002';
// The heads sort by id, so Version 1 is HEAD_A (port 2200) and Version 2 is HEAD_B (port 2201).
const HEAD_A = '0a000000-0000-4000-8000-00000000000a';
const HEAD_B = '0b000000-0000-4000-8000-00000000000b';

/** A host fork: two versions that differ in port, each with a password that the review names and never shows. */
const HOST_FORK: MockForkSeed = {
  itemId: ITEM,
  kind: 'host',
  heads: [
    {
      headId: HEAD_A,
      fields: [
        { name: 'name', value: 'api-01' },
        { name: 'hostname', value: '10.0.4.11' },
        { name: 'port', value: '2200' },
      ],
      secretFields: ['password'],
    },
    {
      headId: HEAD_B,
      fields: [
        { name: 'name', value: 'api-01' },
        { name: 'hostname', value: '10.0.4.11' },
        { name: 'port', value: '2201' },
      ],
      secretFields: ['password'],
    },
  ],
};

/** A host whose second version deletes it. The first version names it, so the confirmation can name it. */
const DELETED_HOST_FORK: MockForkSeed = {
  itemId: ITEM,
  kind: 'host',
  heads: [
    { headId: HEAD_A, fields: [{ name: 'name', value: 'api-01' }, { name: 'port', value: '2200' }], secretFields: [] },
    { headId: HEAD_B, deleted: true },
  ],
};

/** An identity whose second version deletes it. Its content has no name field, so the confirmation names its type. */
const IDENTITY_FORK: MockForkSeed = {
  itemId: OTHER_ITEM,
  kind: 'identity',
  heads: [
    { headId: HEAD_A, fields: [{ name: 'label', value: 'ops' }], secretFields: [] },
    { headId: HEAD_B, deleted: true },
  ],
};

/** Renders the review on its own, with `api` as the backend. */
function renderDialog(api: BettermApi, onChanged = vi.fn()) {
  render(withProviders(api, <ForkReviewDialog onClose={() => undefined} onChanged={onChanged} />));
  return onChanged;
}

async function reviewDialog() {
  return screen.findByRole('dialog', { name: 'Review conflicts' });
}

describe('conflict review dialog', () => {
  it('shows each version side by side, with the secret field named and never valued', async () => {
    renderDialog(createMockBackend({ latencyMs: 0, forks: [HOST_FORK] }));
    const dialog = await reviewDialog();
    const first = within(dialog).getByRole('region', { name: 'Version 1' });
    const second = within(dialog).getByRole('region', { name: 'Version 2' });

    expect(within(first).getByText('2200')).toBeTruthy();
    expect(within(second).getByText('2201')).toBeTruthy();
    for (const version of [first, second]) {
      expect(within(version).getByText('10.0.4.11')).toBeTruthy();
      expect(within(version).getByText('Password')).toBeTruthy();
      expect(within(version).getByText('stored, not shown')).toBeTruthy();
    }
    // The mock's vault password is a secret in the test setup, and no part of the review shows it.
    expect(dialog.textContent).not.toContain(MOCK_VAULT_PASSWORD);
  });

  it('offers only Use this version for each version, not Edit and combine or Keep edited', async () => {
    renderDialog(createMockBackend({ latencyMs: 0, forks: [HOST_FORK] }));
    const dialog = await reviewDialog();
    const uses = within(dialog).getAllByRole('button', { name: 'Use this version' });
    expect(uses).toHaveLength(2);
    expect(within(dialog).queryByRole('button', { name: /combine|keep edited/i })).toBeNull();
  });

  it('a choice calls resolveFork with the versions the user was shown and the chosen one', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    const resolve = vi.spyOn(api, 'resolveFork');
    const onChanged = renderDialog(api);
    const dialog = await reviewDialog();

    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 2' })).getByRole('button', { name: 'Use this version' }));

    await waitFor(() => expect(resolve).toHaveBeenCalledTimes(1));
    expect(resolve).toHaveBeenCalledWith(ITEM, [HEAD_A, HEAD_B], HEAD_B);
    // Nothing is left to review, so the dialog says so and the shell is told the count changed.
    expect(await within(dialog).findByText('No conflicts need review.')).toBeTruthy();
    expect(onChanged).toHaveBeenCalled();
  });

  it('holds the list of forks while a choice is written, so the list cannot move under it', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK, IDENTITY_FORK] });
    let finish: () => void = () => undefined;
    vi.spyOn(api, 'resolveFork').mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          finish = resolve;
        }),
    );
    renderDialog(api);
    const dialog = await reviewDialog();
    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 2' })).getByRole('button', { name: 'Use this version' }));

    const items = Array.from(dialog.querySelectorAll<HTMLButtonElement>('button.fork-item'));
    expect(items).toHaveLength(2);
    for (const item of items) expect(item.disabled).toBe(true);

    finish();
    await waitFor(() => {
      const buttons = Array.from(dialog.querySelectorAll<HTMLButtonElement>('button.fork-item'));
      expect(buttons.length).toBeGreaterThan(0);
      expect(buttons.every((item) => !item.disabled)).toBe(true);
    });
  });

  it('a choice made on versions that changed shows the error and loads the versions again', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    const review = vi.spyOn(api, 'forkReview');
    vi.spyOn(api, 'resolveFork').mockRejectedValueOnce(new CoreErrorException('fork-changed', null));
    renderDialog(api);
    const dialog = await reviewDialog();
    expect(review).toHaveBeenCalledTimes(1);

    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 1' })).getByRole('button', { name: 'Use this version' }));

    const alert = await within(dialog).findByRole('alert');
    expect(alert.textContent).toContain('The versions changed while you were reviewing them.');
    expect(alert.textContent).toContain('Nothing was changed.');
    await waitFor(() => expect(review).toHaveBeenCalledTimes(2));
    // The versions are shown again, and the same fork is still open for a choice.
    expect(within(dialog).getByRole('region', { name: 'Version 1' })).toBeTruthy();
    expect(within(dialog).getAllByRole('button', { name: 'Use this version' })).toHaveLength(2);
  });

  it('a choice that fails with another code shows its own sentence', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    vi.spyOn(api, 'resolveFork').mockRejectedValueOnce(new CoreErrorException('vault-io', null));
    renderDialog(api);
    const dialog = await reviewDialog();
    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 1' })).getByRole('button', { name: 'Use this version' }));
    const alert = await within(dialog).findByRole('alert');
    expect(alert.textContent).toContain('Betterm could not read or write the vault.');
  });

  it('a version that fails to load is not offered, so no choice names the item shown before', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK, IDENTITY_FORK] });
    const resolve = vi.spyOn(api, 'resolveFork');
    const review = vi.spyOn(api, 'forkReview');
    renderDialog(api);
    const dialog = await reviewDialog();
    await within(dialog).findByRole('region', { name: 'Version 1' });

    // The second item's versions fail to load. The host versions shown before must not stay on screen with its selection.
    review.mockRejectedValueOnce(new CoreErrorException('vault-io', null));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Identity: conflict 2' }));

    expect(await within(dialog).findByText('The conflicts could not be loaded. Try again.')).toBeTruthy();
    expect(within(dialog).queryAllByRole('button', { name: 'Use this version' })).toHaveLength(0);
    expect(within(dialog).queryByRole('region', { name: 'Version 1' })).toBeNull();
    expect(resolve).not.toHaveBeenCalled();

    // Retry loads the second item, and the choice names that item with its own versions.
    fireEvent.click(within(dialog).getByRole('button', { name: 'Retry' }));
    fireEvent.click(await within(dialog).findByRole('button', { name: 'Use this version' }));
    await waitFor(() => expect(resolve).toHaveBeenCalledTimes(1));
    expect(resolve).toHaveBeenCalledWith(OTHER_ITEM, [HEAD_A, HEAD_B], HEAD_A);
  });
});

describe('deleted version in the conflict review', () => {
  it('shows Delete, a danger outline, for a deleted version, and Use this version only for content', async () => {
    renderDialog(createMockBackend({ latencyMs: 0, forks: [DELETED_HOST_FORK] }));
    const dialog = await reviewDialog();
    const content = within(dialog).getByRole('region', { name: 'Version 1' });
    const deleted = within(dialog).getByRole('region', { name: 'Version 2' });

    expect(within(content).getByRole('button', { name: 'Use this version' })).toBeTruthy();
    expect(within(deleted).queryByRole('button', { name: 'Use this version' })).toBeNull();
    expect(within(deleted).getByText('This version deletes the item.')).toBeTruthy();
    const remove = within(deleted).getByRole('button', { name: 'Delete' });
    expect(remove.className).toContain('btn-danger');
    expect(remove.className).not.toContain('btn-primary');
  });

  it('the confirmation names the item, with Cancel as the default focus', async () => {
    renderDialog(createMockBackend({ latencyMs: 0, forks: [DELETED_HOST_FORK] }));
    const dialog = await reviewDialog();
    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 2' })).getByRole('button', { name: 'Delete' }));

    const confirm = await screen.findByRole('dialog', { name: 'Delete api-01?' });
    expect(within(confirm).getByText('The item is removed. Every version stays in its history.')).toBeTruthy();
    expect(document.activeElement).toBe(within(confirm).getByRole('button', { name: 'Cancel' }));
  });

  it('names the type of the item when no content version has a name field', async () => {
    renderDialog(createMockBackend({ latencyMs: 0, forks: [IDENTITY_FORK] }));
    const dialog = await reviewDialog();
    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 2' })).getByRole('button', { name: 'Delete' }));
    expect(await screen.findByRole('dialog', { name: 'Delete Identity?' })).toBeTruthy();
  });

  it('Cancel calls nothing, and the deletion is still offered', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [DELETED_HOST_FORK] });
    const resolve = vi.spyOn(api, 'resolveFork');
    renderDialog(api);
    const dialog = await reviewDialog();
    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 2' })).getByRole('button', { name: 'Delete' }));
    const confirm = await screen.findByRole('dialog', { name: 'Delete api-01?' });

    fireEvent.click(within(confirm).getByRole('button', { name: 'Cancel' }));

    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Delete api-01?' })).toBeNull());
    expect(resolve).not.toHaveBeenCalled();
    expect(within(within(dialog).getByRole('region', { name: 'Version 2' })).getByRole('button', { name: 'Delete' })).toBeTruthy();
  });

  it('confirm calls resolveFork with the seen heads and the deleted head id, and nothing else', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [DELETED_HOST_FORK] });
    const resolve = vi.spyOn(api, 'resolveFork');
    const onChanged = renderDialog(api);
    const dialog = await reviewDialog();
    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 2' })).getByRole('button', { name: 'Delete' }));
    const confirm = await screen.findByRole('dialog', { name: 'Delete api-01?' });

    fireEvent.click(within(confirm).getByRole('button', { name: 'Delete' }));

    await waitFor(() => expect(resolve).toHaveBeenCalledTimes(1));
    expect(resolve).toHaveBeenCalledWith(ITEM, [HEAD_A, HEAD_B], HEAD_B);
    expect(await within(dialog).findByText('No conflicts need review.')).toBeTruthy();
    expect(onChanged).toHaveBeenCalled();
  });
});

describe('conflict banner in the shell', () => {
  it('counts the forks, opens the review, and a choice that closes the host fork brings the hosts back', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    render(withProviders(api, <App />));

    // The host fork hides the host list, so the shell shows the conflict in place of it.
    expect(await screen.findByText(/Two versions of this item differ/)).toBeTruthy();
    expect(screen.getByText('1 conflict needs review')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Review' }));
    const dialog = await reviewDialog();
    fireEvent.click(within(within(dialog).getByRole('region', { name: 'Version 1' })).getByRole('button', { name: 'Use this version' }));
    await within(dialog).findByText('No conflicts need review.');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));

    await waitFor(() => expect(screen.queryByText('1 conflict needs review')).toBeNull());
    expect(await screen.findByText('api-01')).toBeTruthy();
    expect(screen.queryByText(/Two versions of this item differ/)).toBeNull();
  });

  it('shows no banner when no fork is open', async () => {
    render(withProviders(createMockBackend({ latencyMs: 0 }), <App />));
    expect(await screen.findByText('api-01')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Review' })).toBeNull();
  });
});
