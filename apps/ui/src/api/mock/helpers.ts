// The helpers the methods share: the event emitter, the session and SFTP lookups, the host-key rule, and the fake
// shell. They read and write the mock state that createMockState builds.
import { encodeBase64 } from '../base64';
import { CoreErrorException } from '../errors';
import type { SessionEvent, SessionState } from '../types';
import { isRestricted, parentOf } from './paths';
import { nowSeconds, storeKnownHost, type MockState } from './state';
import type { MockHost, MockNode, MockSession, MockSftpSession, SftpCall } from './types';

export const encoder = new TextEncoder();
export const decoder = new TextDecoder();

export function createHelpers(state: MockState) {
  const { hosts, knownKeys, sessions, sftpSessions, tree, listeners, sftpCalls } = state;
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
    if (state.vault.status === 'absent') throw new CoreErrorException('vault-absent', null);
    if (state.vault.status === 'locked') throw new CoreErrorException('vault-locked', null);
  }

  function requireVault(): void {
    if (state.vault.status === 'absent') throw new CoreErrorException('vault-absent', null);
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
   * with no trust override in this build. A trust stores the key as a current record, as the core does.
   */
  function checkHostKey(host: MockHost, trustHostKey: boolean): void {
    const hostId = host.view.id;
    const known = knownKeys.get(hostId);
    if (known === undefined) {
      if (!trustHostKey) throw new CoreErrorException('host-key-unknown', host.presentedKey);
      knownKeys.set(hostId, host.presentedKey);
      storeKnownHost(state, host.view, host.presentedKey, nowSeconds());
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
    emit,
    output,
    setState,
    requireUnlocked,
    requireVault,
    requireHost,
    requireSession,
    checkHostKey,
    record,
    requireSftp,
    requireNode,
    requireParentDir,
    prompt,
    shellInput,
  };
}

export type MockHelpers = ReturnType<typeof createHelpers>;
