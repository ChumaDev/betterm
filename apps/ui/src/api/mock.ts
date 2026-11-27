// In-memory backend for the browser and the tests. It implements the same contract as the Tauri commands, with the
// same error codes and event order. Nothing is written to disk. The mock keeps no secret: it records only whether a
// credential was given, so a password or key never sits in this module's state.
import { CoreErrorException } from './errors';
import { decodeBase64, encodeBase64 } from './base64';
import type { BettermApi, HostInput, HostView, SessionEvent, SessionState } from './types';

export interface MockOptions {
  /** Delay before a session reaches "connected", in milliseconds. Tests pass 0. */
  latencyMs?: number;
  /** Host ids whose authentication fails. The session reports the error state with code auth-failed. */
  failAuthHostIds?: readonly string[];
  /** Host ids whose saved key differs from the key the server presents. These connect with host-key-changed. */
  changedKeyHostIds?: readonly string[];
}

interface MockHost {
  view: HostView;
  /** True when add_host supplied a credential. The value itself is not kept. */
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

const encoder = new TextEncoder();
const decoder = new TextDecoder();

function cloneView(view: HostView): HostView {
  return { ...view, tags: [...view.tags] };
}

function isValidHostname(hostname: string): boolean {
  return hostname.length > 0 && !/\s/.test(hostname);
}

function validateInput(input: HostInput): void {
  const invalid = (): never => {
    throw new CoreErrorException('invalid-input', null);
  };
  if (input.name.trim() === '') invalid();
  if (!isValidHostname(input.hostname)) invalid();
  if (!Number.isInteger(input.port) || input.port < 1 || input.port > 65535) invalid();
  if (input.username.trim() === '') invalid();
  if (input.auth.kind === 'password' && input.auth.password === '') invalid();
  if (input.auth.kind === 'key' && !input.auth.keyPem.includes('PRIVATE KEY')) invalid();
}

export function createMockBackend(options: MockOptions = {}): BettermApi {
  const latencyMs = options.latencyMs ?? 150;
  const failAuth = new Set(options.failAuthHostIds ?? []);
  const changedKey = new Set(options.changedKeyHostIds ?? []);

  const hosts = new Map<string, MockHost>();
  // The key the user trusted for each host. A host with no entry is unknown.
  const knownKeys = new Map<string, string>();
  const sessions = new Map<string, MockSession>();
  const listeners = new Set<(event: SessionEvent) => void>();
  let hostCounter = 0;
  let sessionCounter = 0;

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
      return [...hosts.values()].map((host) => cloneView(host.view));
    },

    async addHost(input) {
      validateInput(input);
      hostCounter += 1;
      const id = `mock-host-${hostCounter}`;
      const view: HostView = {
        id,
        name: input.name.trim(),
        group: input.group && input.group.trim() !== '' ? input.group.trim() : null,
        hostname: input.hostname,
        port: input.port,
        username: input.username.trim(),
        authKind: input.auth.kind === 'password' ? 'password' : 'key',
        tags: input.tags.map((tag) => tag.trim()).filter((tag) => tag !== ''),
      };
      hosts.set(id, { view, hasCredential: true, presentedKey: `SHA256:mock-${id}` });
      return cloneView(view);
    },

    async removeHost(hostId) {
      requireHost(hostId);
      hosts.delete(hostId);
      knownKeys.delete(hostId);
    },

    async connect(hostId, trustHostKey, cols, rows) {
      const host = requireHost(hostId);
      const known = knownKeys.get(hostId);
      if (known === undefined) {
        if (!trustHostKey) throw new CoreErrorException('host-key-unknown', host.presentedKey);
        knownKeys.set(hostId, host.presentedKey);
      } else if (known !== host.presentedKey) {
        // A changed key is a hard block. There is no trust override in this build.
        throw new CoreErrorException('host-key-changed', host.presentedKey);
      }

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

    onSessionEvent(handler) {
      listeners.add(handler);
      return () => {
        listeners.delete(handler);
      };
    },
  };
}
