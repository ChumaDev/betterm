// Quick connect's address format: user@host or user@host:port (docs/DESIGN.md section 5.1, Quick connect). The port is
// optional and is 22 when it is left out. An IPv6 address must be in brackets, as in user@[2001:db8::1]:2222, so the
// colons of the address and the port never mix. Errors are message IDs, so the dialog shows the text in each locale.

export interface QuickTarget {
  username: string;
  hostname: string;
  port: number;
}

export type QuickConnectError = 'quick-error-format' | 'quick-error-user' | 'quick-error-host' | 'quick-error-port';

export type QuickConnectResult = { ok: true; target: QuickTarget } | { ok: false; error: QuickConnectError };

const DEFAULT_PORT = 22;
/** A host name or an IPv4 address: letters, digits, dots, hyphens and underscores. */
const HOST_NAME = /^[A-Za-z0-9._-]+$/;
/** An IPv6 address inside brackets: hexadecimal digits, colons and dots (for an embedded IPv4 part). */
const IPV6 = /^[0-9A-Fa-f:.]+$/;
/** A user name: no spaces and none of the characters that separate the parts of the address. */
const USER = /^[^\s@:[\]]+$/;

function fail(error: QuickConnectError): QuickConnectResult {
  return { ok: false, error };
}

/** Parses the port text. An empty text, a non-number and a number out of range are all refused. */
function parsePort(text: string | undefined): number | null {
  if (text === undefined) return DEFAULT_PORT;
  if (!/^\d{1,5}$/.test(text)) return null;
  const port = Number(text);
  return port >= 1 && port <= 65535 ? port : null;
}

/** Splits the part after the @ sign into a host and a port text. Null when the brackets or the colons are wrong. */
function splitHost(rest: string): { host: string; port: string | undefined } | null {
  if (rest.startsWith('[')) {
    const close = rest.indexOf(']');
    if (close === -1) return null;
    const host = rest.slice(1, close);
    const after = rest.slice(close + 1);
    if (after === '') return { host, port: undefined };
    if (!after.startsWith(':')) return null;
    return { host, port: after.slice(1) };
  }
  const colons = rest.split(':').length - 1;
  if (colons === 0) return { host: rest, port: undefined };
  // A second colon without brackets belongs to an IPv6 address, which the format asks to bracket.
  if (colons > 1) return null;
  const [host = '', port = ''] = rest.split(':');
  return { host, port };
}

/** Validates a quick connect address. The first failing part decides the error. */
export function parseQuickConnect(raw: string): QuickConnectResult {
  const text = raw.trim();
  const at = text.indexOf('@');
  if (at === -1) return fail('quick-error-format');

  const username = text.slice(0, at);
  if (username === '' || !USER.test(username)) return fail('quick-error-user');

  const rest = text.slice(at + 1);
  const split = splitHost(rest);
  if (split === null) return fail('quick-error-host');
  const { host, port: portText } = split;
  const bracketed = rest.startsWith('[');
  const hostOk = bracketed ? IPV6.test(host) && host.includes(':') : HOST_NAME.test(host);
  if (!hostOk) return fail('quick-error-host');

  const port = parsePort(portText);
  if (port === null) return fail('quick-error-port');

  return { ok: true, target: { username, hostname: host, port } };
}

/** The address as the user types it: user@host, with the port only when it is not 22. IPv6 gets its brackets. */
export function formatQuickTarget(target: QuickTarget): string {
  const host = target.hostname.includes(':') ? `[${target.hostname}]` : target.hostname;
  const base = `${target.username}@${host}`;
  return target.port === DEFAULT_PORT ? base : `${base}:${target.port}`;
}
