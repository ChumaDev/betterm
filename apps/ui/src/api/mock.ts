// In-memory backend for the browser and the tests. It implements the same contract as the Tauri commands, with the
// same error codes and event order. Nothing is written to disk, and nothing is read from disk either: the SFTP tree,
// the ssh config import and the file pickers are all stand-ins. The mock keeps no host secret: it records only whether a
// credential was given, so a password or key never sits in this module's state. The vault is the one exception. Its
// master password is the fixed test value MOCK_VAULT_PASSWORD unless the mock created the vault, and it lives only in
// this closure, for tests and screenshots. It is never logged and never stored outside the page.
//
// The backend is split by area in ./mock/: the state, the shared helpers, and one module of methods per area. Forks are
// seeded only through the options (MockOptions.forks), so the mock has none in normal use.
import type { BettermApi } from './types';
import { createHelpers } from './mock/helpers';
import { hostsMethods } from './mock/hosts';
import { knownHostsMethods } from './mock/known';
import { sessionsMethods } from './mock/sessions';
import { sftpMethods } from './mock/sftp';
import { activityMethods } from './mock/activity';
import { createMockState } from './mock/state';
import { forksMethods } from './mock/forks';
import { syncMethods } from './mock/sync';
import type { MockOptions } from './mock/types';
import { vaultMethods } from './mock/vault';

export { MOCK_RECOVERY_CODE, MOCK_VAULT_PASSWORD } from './mock/state';
export { MOCK_SFTP_HOME } from './mock/paths';
export type { MockForkHeadSeed, MockForkSeed, MockOptions, SftpCall } from './mock/types';

export function createMockBackend(options: MockOptions = {}): BettermApi {
  const state = createMockState(options);
  const helpers = createHelpers(state);
  return {
    ...hostsMethods(state, helpers),
    ...sessionsMethods(state, helpers),
    ...sftpMethods(state, helpers),
    ...vaultMethods(state, helpers),
    ...knownHostsMethods(state, helpers),
    ...forksMethods(state, helpers),
    ...syncMethods(state, helpers),
    ...activityMethods(),
  };
}
