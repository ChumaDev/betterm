// In-memory backend for the browser and the tests. It implements the same contract as the Tauri commands, with the
// same error codes and event order. Nothing is written to disk, and nothing is read from disk either: the SFTP tree,
// the ssh config import and the file pickers are all stand-ins. The mock keeps no host secret: it records only whether a
// credential was given, so a password or key never sits in this module's state. The vault is the one exception. Its
// master password is the fixed test value MOCK_VAULT_PASSWORD unless the mock created the vault, and it lives only in
// this closure, for tests and screenshots. It is never logged and never stored outside the page.
import { CoreErrorException } from './errors';
import { decodeBase64, encodeBase64 } from './base64';
import type {
  BettermApi,
  HostAuthInput,
  HostInput,
  HostView,
  ImportResult,
  RecoveryCodeView,
  SessionEvent,
  SessionState,
  SftpEntry,
  VaultStatus,
} from './types';

/** One call the mock's SFTP answered, recorded in order when the caller passes an array as sftpCalls. */
export interface SftpCall {
  op: 'open' | 'home' | 'list' | 'mkdir' | 'rename' | 'remove' | 'upload' | 'download' | 'close';
  path?: string;
  toPath?: string;
  localPath?: string;
  isDir?: boolean;
}

/** The master password of the mock vault when the mock starts with a vault. It is a test value, not a secret. */
export const MOCK_VAULT_PASSWORD = 'correct horse';
/** The recovery code the mock returns from create_vault and accepts in restore_vault. It is a test value: 56 Base32 characters. */
export const MOCK_RECOVERY_CODE = 'MOCK'.repeat(14);

export interface MockOptions {
  /** Delay before a session reaches "connected", in milliseconds. Tests pass 0. */
  latencyMs?: number;
  /**
   * The vault at start. Unlocked by default, so the app shell renders at once. `locked` starts with a vault that opens
   * with MOCK_VAULT_PASSWORD, and `absent` starts with no vault until create_vault runs.
   */
  vault?: VaultStatus;
  /** Host ids whose authentication fails. The session reports the error state with code auth-failed. */
  failAuthHostIds?: readonly string[];
  /** Host ids whose saved key differs from the key the server presents. These connect with host-key-changed. */
  changedKeyHostIds?: readonly string[];
  /** Receives one entry per SFTP call. The mock keeps the entries in memory only and never logs them. */
  sftpCalls?: SftpCall[];
}

interface MockHost {
  view: HostView;
  /** True when a credential was given. The value itself is not kept. */
  hasCredential: boolean;
  /** The key the server presents. A stand-in for a real fingerprint, labelled as a mock. */
  presentedKey: string;
}

interface MockSession {
  id: string;
  hostId: string;
  state: SessionState;
  cols: number;
  rows: number;
  line: string;
  escaping: boolean;
}

interface MockNode {
  kind: 'dir' | 'file';
  size: number | null;
  modifiedMs: number;
}

interface MockSftpSession {
  hostId: string;
  open: boolean;
}

const DEMO_HOSTS: ReadonlyArray<{ view: HostView; trusted: boolean }> = [
  {
    view: {
      id: 'demo-api-01',
      name: 'api-01',
      group: 'Production',
      hostname: '10.0.4.11',
      port: 22,
      username: 'deploy',
      authKind: 'key',
      tags: ['web'],
    },
    trusted: true,
  },
  {
    view: {
      id: 'demo-pi-nas',
      name: 'pi-nas',
      group: 'Home lab',
      hostname: '192.168.1.20',
      port: 22,
      username: 'admin',
      authKind: 'password',
      tags: ['storage'],
    },
    // The one demo host whose key is unknown, so the first connect asks the user to trust it.
    trusted: false,
  },
  {
    view: {
      id: 'demo-build-01',
      name: 'build-01',
      group: null,
      hostname: '10.0.4.40',
      port: 22,
      username: 'deploy',
      authKind: 'password',
      tags: ['ci'],
    },
    trusted: true,
  },
];

/** The entries the mock's ~/.ssh/config holds. Two are new and one needs a passphrase, so the import skips it. */
const SSH_CONFIG_NEW_HOSTS: ReadonlyArray<Pick<HostView, 'name' | 'hostname' | 'port' | 'username'>> = [
  { name: 'staging-web', hostname: '10.0.7.21', port: 22, username: 'deploy' },
  { name: 'db-replica', hostname: '10.0.5.44', port: 2222, username: 'postgres' },
];
const SSH_CONFIG_SKIPPED: ReadonlyArray<{ alias: string; reason: string }> = [
  { alias: 'legacy-bastion', reason: 'passphrase-protected-key' },
];

/** The home folder the mock's SFTP tree starts in. */
export const MOCK_SFTP_HOME = '/home/deploy';

const encoder = new TextEncoder();
const decoder = new TextDecoder();

const MOCK_MODIFIED_MS = Date.UTC(2026, 10, 20, 9, 30);

function cloneView(view: HostView): HostView {
  return { ...view, tags: [...view.tags] };
}

function invalid(): never {
  throw new CoreErrorException('invalid-input', null);
}

function isValidHostname(hostname: string): boolean {
  return hostname.length > 0 && !/\s/.test(hostname);
}

function normalizeGroup(group: string | null): string | null {
  return group && group.trim() !== '' ? group.trim() : null;
}

function normalizeTags(tags: readonly string[]): string[] {
  return tags.map((tag) => tag.trim()).filter((tag) => tag !== '');
}

/** Checks every field except the credential, which the caller checks separately. */
function validateFields(input: HostInput): void {
  if (input.name.trim() === '') invalid();
  if (!isValidHostname(input.hostname)) invalid();
  if (!Number.isInteger(input.port) || input.port < 1 || input.port > 65535) invalid();
  if (input.username.trim() === '') invalid();
}

function validateSecret(auth: HostAuthInput): void {
  if (auth.kind === 'password' && auth.password === '') invalid();
  if (auth.kind === 'key' && !auth.keyPem.includes('PRIVATE KEY')) invalid();
}

/** The recovery code as the core compares it: no hyphens or spaces, and upper case. */
function canonicalRecoveryCode(code: string): string {
  return code.replace(/[\s-]/g, '').toUpperCase();
}

function seedSftpTree(): Map<string, MockNode> {
  const tree = new Map<string, MockNode>();
  const dir = (path: string) => tree.set(path, { kind: 'dir', size: null, modifiedMs: MOCK_MODIFIED_MS });
  const file = (path: string, size: number) => tree.set(path, { kind: 'file', size, modifiedMs: MOCK_MODIFIED_MS });
  dir('/');
  dir('/home');
  dir(MOCK_SFTP_HOME);
  dir(`${MOCK_SFTP_HOME}/app`);
  file(`${MOCK_SFTP_HOME}/app/config.yml`, 2048);
  dir(`${MOCK_SFTP_HOME}/logs`);
  file(`${MOCK_SFTP_HOME}/logs/service.log`, 40960);
  dir(`${MOCK_SFTP_HOME}/backups`);
  file(`${MOCK_SFTP_HOME}/README.md`, 512);
  dir('/root');
  return tree;
}

/** The folder above a path, or null for the root. */
function parentOf(path: string): string | null {
  if (path === '/') return null;
  const at = path.lastIndexOf('/');
  return at === 0 ? '/' : path.slice(0, at);
}

function basenameOf(path: string): string {
  return path.slice(path.lastIndexOf('/') + 1);
}

/** Returns the absolute form of a remote path. A relative path, or one with a dot segment, is invalid. */
function normalizePath(raw: string): string {
  if (!raw.startsWith('/')) throw new CoreErrorException('invalid-path', null);
  const parts = raw.split('/').filter((part) => part !== '');
  if (parts.some((part) => part === '.' || part === '..')) throw new CoreErrorException('invalid-path', null);
  return `/${parts.join('/')}`;
}

/** The stand-in for a folder the account cannot read. */
function isRestricted(path: string): boolean {
  return path === '/root' || path.startsWith('/root/');
}

export function createMockBackend(options: MockOptions = {}): BettermApi {
  const latencyMs = options.latencyMs ?? 150;
  const failAuth = new Set(options.failAuthHostIds ?? []);
  const changedKey = new Set(options.changedKeyHostIds ?? []);
  const sftpCalls = options.sftpCalls;

  const hosts = new Map<string, MockHost>();
  let vaultStatus: VaultStatus = options.vault ?? 'unlocked';
  // The mock's vault password. Null while no vault exists. See the module comment for why it is held at all.
  let vaultPassword: string | null = vaultStatus === 'absent' ? null : MOCK_VAULT_PASSWORD;
  // The key the user trusted for each host. A host with no entry is unknown.
  const knownKeys = new Map<string, string>();
  const sessions = new Map<string, MockSession>();
  const sftpSessions = new Map<string, MockSftpSession>();
  const tree = seedSftpTree();
  const listeners = new Set<(event: SessionEvent) => void>();
  let hostCounter = 0;
  let importCounter = 0;
  let sessionCounter = 0;
  let sftpCounter = 0;

  for (const seed of DEMO_HOSTS) {
    const presentedKey = `SHA256:mock-${seed.view.id}`;
    hosts.set(seed.view.id, { view: cloneView(seed.view), hasCredential: true, presentedKey });
    if (changedKey.has(seed.view.id)) {
      knownKeys.set(seed.view.id, `SHA256:mock-previous-${seed.view.id}`);
    } else if (seed.trusted) {
      knownKeys.set(seed.view.id, presentedKey);
    }
  }

  function emit(event: SessionEvent): void {
    for (const listener of listeners) listener(event);
  }

  function output(session: MockSession, text: string): void {
    emit({ sessionId: session.id, kind: 'output', dataB64: encodeBase64(encoder.encode(text)) });
  }

  function setState(session: MockSession, state: SessionState, code: string | null): void {
    session.state = state;
    emit({ sessionId: session.id, kind: 'state', state, code });
  }

  /** Host operations need an open vault, as the core needs the vault key to read the host records. */
  function requireUnlocked(): void {
    if (vaultStatus === 'absent') throw new CoreErrorException('vault-absent', null);
    if (vaultStatus === 'locked') throw new CoreErrorException('vault-locked', null);
  }

  function requireVault(): void {
    if (vaultStatus === 'absent') throw new CoreErrorException('vault-absent', null);
  }

  function requireHost(hostId: string): MockHost {
    const host = hosts.get(hostId);
    if (!host) throw new CoreErrorException('not-found', null);
    return host;
  }

  function requireSession(sessionId: string): MockSession {
    const session = sessions.get(sessionId);
    if (!session) throw new CoreErrorException('not-found', null);
    return session;
  }

  /**
   * The host-key rule for connect and for SFTP. An unknown key needs the user's trust. A changed key is a hard block
   * with no trust override in this build.
   */
  function checkHostKey(host: MockHost, trustHostKey: boolean): void {
    const hostId = host.view.id;
    const known = knownKeys.get(hostId);
    if (known === undefined) {
      if (!trustHostKey) throw new CoreErrorException('host-key-unknown', host.presentedKey);
      knownKeys.set(hostId, host.presentedKey);
    } else if (known !== host.presentedKey) {
      throw new CoreErrorException('host-key-changed', host.presentedKey);
    }
  }

  function record(call: SftpCall): void {
    sftpCalls?.push(call);
  }

  function requireSftp(sftpId: string): MockSftpSession {
    const session = sftpSessions.get(sftpId);
    if (!session) throw new CoreErrorException('not-found', null);
    if (!session.open) throw new CoreErrorException('sftp-closed', null);
    return session;
  }

  /** The node at a path, or a not-found error. */
  function requireNode(path: string): MockNode {
    const node = tree.get(path);
    if (!node) throw new CoreErrorException('not-found', null);
    return node;
  }

  /** Checks that the folder above a new path exists and is a folder. */
  function requireParentDir(path: string): void {
    const parent = parentOf(path);
    if (parent === null) throw new CoreErrorException('invalid-path', null);
    const node = requireNode(parent);
    if (node.kind !== 'dir') throw new CoreErrorException('sftp-failed', null);
    if (isRestricted(path)) throw new CoreErrorException('permission-denied', null);
  }

  function prompt(host: MockHost): string {
    return `${host.view.username}@${host.view.name}:~$ `;
  }

  /** Runs the fake shell over the bytes a keypress sends. Enter echoes the line, Ctrl C cancels it, and `exit` ends it. */
  function shellInput(session: MockSession, host: MockHost, bytes: Uint8Array): void {
    let out = '';
    const flush = (): void => {
      if (out !== '') output(session, out);
      out = '';
    };
    for (const ch of decoder.decode(bytes, { stream: true })) {
      if (session.escaping) {
        // Skip an escape sequence such as an arrow key, up to its final letter or tilde.
        if (/[A-Za-z~]/.test(ch)) session.escaping = false;
        continue;
      }
      if (ch === '\x1b') {
        session.escaping = true;
      } else if (ch === '\r' || ch === '\n') {
        const line = session.line.trim();
        session.line = '';
        out += '\r\n';
        if (line === 'exit') {
          out += 'logout\r\n';
          flush();
          setState(session, 'closed', null);
          return;
        }
        if (line !== '') out += `${line}: fake shell, nothing runs here\r\n`;
        out += prompt(host);
      } else if (ch === '\x7f' || ch === '\b') {
        if (session.line.length > 0) {
          session.line = session.line.slice(0, -1);
          out += '\b \b';
        }
      } else if (ch === '\x03') {
        session.line = '';
        out += '^C\r\n' + prompt(host);
      } else if (ch >= ' ') {
        session.line += ch;
        out += ch;
      }
    }
    flush();
  }

  return {
    async listHosts() {
      requireUnlocked();
      return [...hosts.values()].map((host) => cloneView(host.view));
    },

    async vaultStatus() {
      return vaultStatus;
    },

    async createVault(password) {
      if (vaultStatus !== 'absent') throw new CoreErrorException('vault-exists', null);
      if (password === '') invalid();
      vaultPassword = password;
      vaultStatus = 'unlocked';
      const view: RecoveryCodeView = { code: MOCK_RECOVERY_CODE };
      return view;
    },

    async unlockVault(password) {
      requireVault();
      if (vaultStatus === 'unlocked') return;
      if (password !== vaultPassword) throw new CoreErrorException('wrong-password', null);
      vaultStatus = 'unlocked';
    },

    async lockVault() {
      requireVault();
      vaultStatus = 'locked';
    },

    async restoreVault(recoveryCode, newPassword) {
      requireVault();
      if (canonicalRecoveryCode(recoveryCode) !== MOCK_RECOVERY_CODE) {
        throw new CoreErrorException('recovery-invalid', null);
      }
      if (newPassword === '') invalid();
      vaultPassword = newPassword;
      vaultStatus = 'unlocked';
    },

    async addHost(input) {
      requireUnlocked();
      validateFields(input);
      // add_host never takes null: the credential is required for a new host.
      if (input.auth === null) invalid();
      validateSecret(input.auth);
      hostCounter += 1;
      const id = `mock-host-${hostCounter}`;
      const view: HostView = {
        id,
        name: input.name.trim(),
        group: normalizeGroup(input.group),
        hostname: input.hostname,
        port: input.port,
        username: input.username.trim(),
        authKind: input.auth.kind === 'password' ? 'password' : 'key',
        tags: normalizeTags(input.tags),
      };
      hosts.set(id, { view, hasCredential: true, presentedKey: `SHA256:mock-${id}` });
      return cloneView(view);
    },

    async updateHost(hostId, input) {
      requireUnlocked();
      const host = requireHost(hostId);
      validateFields(input);
      // A null credential keeps the stored secret. A given one replaces it and must be valid.
      if (input.auth !== null) validateSecret(input.auth);
      host.view = {
        ...host.view,
        name: input.name.trim(),
        group: normalizeGroup(input.group),
        hostname: input.hostname,
        port: input.port,
        username: input.username.trim(),
        tags: normalizeTags(input.tags),
        authKind: input.auth === null ? host.view.authKind : input.auth.kind === 'password' ? 'password' : 'key',
      };
      if (input.auth !== null) host.hasCredential = true;
      return cloneView(host.view);
    },

    async removeHost(hostId) {
      requireUnlocked();
      requireHost(hostId);
      hosts.delete(hostId);
      knownKeys.delete(hostId);
    },

    async importSshConfig(_path) {
      requireUnlocked();
      // The mock never reads a file. Every call looks at the same stand-in configuration.
      const imported: HostView[] = [];
      for (const entry of SSH_CONFIG_NEW_HOSTS) {
        const exists = [...hosts.values()].some((host) => host.view.name === entry.name);
        if (exists) continue;
        importCounter += 1;
        const id = `mock-import-${importCounter}`;
        const view: HostView = {
          id,
          name: entry.name,
          group: null,
          hostname: entry.hostname,
          port: entry.port,
          username: entry.username,
          authKind: 'key',
          tags: [],
        };
        hosts.set(id, { view, hasCredential: true, presentedKey: `SHA256:mock-${id}` });
        imported.push(cloneView(view));
      }
      const result: ImportResult = {
        imported,
        skipped: SSH_CONFIG_SKIPPED.map((entry) => ({ ...entry })),
      };
      return result;
    },

    async connect(hostId, trustHostKey, cols, rows) {
      requireUnlocked();
      const host = requireHost(hostId);
      checkHostKey(host, trustHostKey);

      sessionCounter += 1;
      const session: MockSession = {
        id: `mock-session-${sessionCounter}`,
        hostId,
        state: 'connecting',
        cols,
        rows,
        line: '',
        escaping: false,
      };
      sessions.set(session.id, session);

      setTimeout(() => {
        if (session.state !== 'connecting') return;
        setState(session, 'connecting', null);
        output(session, `Connecting to ${host.view.name}...\r\n`);
      }, 0);

      setTimeout(() => {
        if (session.state !== 'connecting') return;
        if (!host.hasCredential || failAuth.has(hostId)) {
          output(session, 'Authentication failed.\r\n');
          setState(session, 'error', 'auth-failed');
          return;
        }
        output(session, `Connected as ${host.view.username}.\r\n`);
        setState(session, 'connected', null);
        output(session, prompt(host));
      }, latencyMs);

      return session.id;
    },

    async sessionWrite(sessionId, dataB64) {
      const session = requireSession(sessionId);
      if (session.state === 'closed' || session.state === 'error') {
        throw new CoreErrorException('session-closed', null);
      }
      if (session.state !== 'connected') return;
      const host = requireHost(session.hostId);
      shellInput(session, host, decodeBase64(dataB64));
    },

    async sessionResize(sessionId, cols, rows) {
      const session = requireSession(sessionId);
      session.cols = cols;
      session.rows = rows;
    },

    async sessionClose(sessionId) {
      const session = requireSession(sessionId);
      if (session.state !== 'closed') setState(session, 'closed', null);
    },

    async sftpOpen(hostId, trustHostKey) {
      requireUnlocked();
      const host = requireHost(hostId);
      checkHostKey(host, trustHostKey);
      if (!host.hasCredential || failAuth.has(hostId)) {
        throw new CoreErrorException('auth-failed', null);
      }
      sftpCounter += 1;
      const sftpId = `mock-sftp-${sftpCounter}`;
      sftpSessions.set(sftpId, { hostId, open: true });
      record({ op: 'open' });
      return sftpId;
    },

    async sftpHome(sftpId) {
      requireSftp(sftpId);
      record({ op: 'home' });
      return MOCK_SFTP_HOME;
    },

    async sftpList(sftpId, path) {
      requireSftp(sftpId);
      const target = normalizePath(path);
      record({ op: 'list', path: target });
      const node = requireNode(target);
      if (node.kind !== 'dir') throw new CoreErrorException('sftp-failed', null);
      if (isRestricted(target)) throw new CoreErrorException('permission-denied', null);
      const entries: SftpEntry[] = [];
      for (const [key, child] of tree) {
        if (key === '/' || parentOf(key) !== target) continue;
        entries.push({
          name: basenameOf(key),
          path: key,
          kind: child.kind,
          size: child.size,
          modifiedMs: child.modifiedMs,
        });
      }
      return entries;
    },

    async sftpDownload(sftpId, remotePath, localPath) {
      requireSftp(sftpId);
      const target = normalizePath(remotePath);
      record({ op: 'download', path: target, localPath });
      const node = requireNode(target);
      if (node.kind !== 'file') throw new CoreErrorException('sftp-failed', null);
      if (isRestricted(target)) throw new CoreErrorException('permission-denied', null);
    },

    async sftpUpload(sftpId, localPath, remotePath) {
      requireSftp(sftpId);
      const target = normalizePath(remotePath);
      record({ op: 'upload', path: target, localPath });
      if (tree.has(target)) throw new CoreErrorException('path-exists', null);
      requireParentDir(target);
      // The mock never reads the local file. It only adds a file of a fixed size to the tree.
      tree.set(target, { kind: 'file', size: 1024, modifiedMs: Date.now() });
    },

    async sftpMkdir(sftpId, path) {
      requireSftp(sftpId);
      const target = normalizePath(path);
      record({ op: 'mkdir', path: target });
      if (target === '/') throw new CoreErrorException('invalid-path', null);
      if (tree.has(target)) throw new CoreErrorException('path-exists', null);
      requireParentDir(target);
      tree.set(target, { kind: 'dir', size: null, modifiedMs: Date.now() });
    },

    async sftpRename(sftpId, fromPath, toPath) {
      requireSftp(sftpId);
      const from = normalizePath(fromPath);
      const to = normalizePath(toPath);
      record({ op: 'rename', path: from, toPath: to });
      if (from === '/' || to === '/') throw new CoreErrorException('invalid-path', null);
      if (to === from || to.startsWith(`${from}/`)) throw new CoreErrorException('invalid-path', null);
      requireNode(from);
      if (isRestricted(from)) throw new CoreErrorException('permission-denied', null);
      if (tree.has(to)) throw new CoreErrorException('path-exists', null);
      requireParentDir(to);
      const moved = [...tree.keys()].filter((key) => key === from || key.startsWith(`${from}/`));
      for (const key of moved) {
        const node = tree.get(key);
        tree.delete(key);
        if (node) tree.set(to + key.slice(from.length), node);
      }
    },

    async sftpRemove(sftpId, path, isDir) {
      requireSftp(sftpId);
      const target = normalizePath(path);
      record({ op: 'remove', path: target, isDir });
      if (target === '/') throw new CoreErrorException('invalid-path', null);
      const node = requireNode(target);
      if (isRestricted(target)) throw new CoreErrorException('permission-denied', null);
      if ((node.kind === 'dir') !== isDir) throw new CoreErrorException('sftp-failed', null);
      for (const key of [...tree.keys()]) {
        if (key === target || key.startsWith(`${target}/`)) tree.delete(key);
      }
    },

    async sftpClose(sftpId) {
      const session = sftpSessions.get(sftpId);
      if (!session) throw new CoreErrorException('not-found', null);
      if (session.open) {
        session.open = false;
        record({ op: 'close' });
      }
    },

    onSessionEvent(handler) {
      listeners.add(handler);
      return () => {
        listeners.delete(handler);
      };
    },
  };
}
