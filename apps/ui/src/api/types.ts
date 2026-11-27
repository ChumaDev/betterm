// The IPC contract between the Rust side and the UI. Commands use camelCase argument names. Every field below is
// camelCase JSON. The Rust side is the other writer of this contract, so change it in both places or not at all.

export type AuthKind = 'password' | 'key';

export interface HostView {
  id: string;
  name: string;
  group: string | null;
  hostname: string;
  port: number;
  username: string;
  authKind: AuthKind;
  tags: string[];
}

export type HostAuthInput =
  | { kind: 'password'; password: string }
  | { kind: 'key'; keyPem: string; passphrase: string | null };

export interface HostInput {
  name: string;
  group: string | null;
  hostname: string;
  port: number;
  username: string;
  tags: string[];
  auth: HostAuthInput;
}

/** The codes the contract defines. The UI adds `ui-unknown` for a failure that does not arrive as a CoreError. */
export type CoreErrorCode =
  | 'host-key-unknown'
  | 'host-key-changed'
  | 'host-key-rejected'
  | 'auth-failed'
  | 'unreachable'
  | 'session-closed'
  | 'not-found'
  | 'invalid-input'
  | 'not-implemented';

export interface CoreError {
  code: CoreErrorCode | (string & {});
  /** For host-key-unknown this is the fingerprint. The detail never contains a secret. */
  detail: string | null;
}

export type SessionState = 'connecting' | 'connected' | 'closed' | 'error';

export type SessionEvent =
  | { sessionId: string; kind: 'output'; dataB64: string }
  | { sessionId: string; kind: 'state'; state: SessionState; code: string | null };

/** The Tauri event name the Rust side emits session events on. */
export const SESSION_EVENT = 'betterm://session-event';

/** The seven commands, with the JavaScript names the UI calls them by. */
export interface BettermApi {
  listHosts(): Promise<HostView[]>;
  addHost(input: HostInput): Promise<HostView>;
  removeHost(hostId: string): Promise<void>;
  connect(hostId: string, trustHostKey: boolean, cols: number, rows: number): Promise<string>;
  sessionWrite(sessionId: string, dataB64: string): Promise<void>;
  sessionResize(sessionId: string, cols: number, rows: number): Promise<void>;
  sessionClose(sessionId: string): Promise<void>;
  /** Subscribes to session events. Returns the function that unsubscribes. */
  onSessionEvent(handler: (event: SessionEvent) => void): () => void;
}
