import { describe, expect, it } from 'vitest';
import { formatQuickTarget, parseQuickConnect } from '../src/state/quickConnect';

describe('quick connect address', () => {
  it('accepts user@host and uses port 22 when none is given', () => {
    expect(parseQuickConnect('deploy@10.0.4.11')).toEqual({
      ok: true,
      target: { username: 'deploy', hostname: '10.0.4.11', port: 22 },
    });
  });

  it('accepts user@host:port and trims the surrounding spaces', () => {
    expect(parseQuickConnect('  ops@build.lan:2222 ')).toEqual({
      ok: true,
      target: { username: 'ops', hostname: 'build.lan', port: 2222 },
    });
  });

  it('accepts a bracketed IPv6 address with or without a port', () => {
    expect(parseQuickConnect('root@[2001:db8::1]')).toEqual({
      ok: true,
      target: { username: 'root', hostname: '2001:db8::1', port: 22 },
    });
    expect(parseQuickConnect('root@[::1]:2200')).toEqual({
      ok: true,
      target: { username: 'root', hostname: '::1', port: 2200 },
    });
  });

  it('refuses an address with no @ sign', () => {
    expect(parseQuickConnect('10.0.4.11')).toEqual({ ok: false, error: 'quick-error-format' });
    expect(parseQuickConnect('')).toEqual({ ok: false, error: 'quick-error-format' });
  });

  it('refuses a missing or malformed user name', () => {
    expect(parseQuickConnect('@10.0.4.11')).toEqual({ ok: false, error: 'quick-error-user' });
    expect(parseQuickConnect('de ploy@10.0.4.11')).toEqual({ ok: false, error: 'quick-error-user' });
  });

  it('refuses a missing or malformed host', () => {
    expect(parseQuickConnect('deploy@')).toEqual({ ok: false, error: 'quick-error-host' });
    expect(parseQuickConnect('deploy@:22')).toEqual({ ok: false, error: 'quick-error-host' });
    expect(parseQuickConnect('deploy@bad host')).toEqual({ ok: false, error: 'quick-error-host' });
    expect(parseQuickConnect('deploy@a@b')).toEqual({ ok: false, error: 'quick-error-host' });
  });

  it('refuses an IPv6 address that is not in brackets', () => {
    expect(parseQuickConnect('deploy@2001:db8::1')).toEqual({ ok: false, error: 'quick-error-host' });
    expect(parseQuickConnect('deploy@[2001:db8::1')).toEqual({ ok: false, error: 'quick-error-host' });
  });

  it('refuses a port that is empty, not a number, or out of range', () => {
    expect(parseQuickConnect('deploy@10.0.4.11:')).toEqual({ ok: false, error: 'quick-error-port' });
    expect(parseQuickConnect('deploy@10.0.4.11:ssh')).toEqual({ ok: false, error: 'quick-error-port' });
    expect(parseQuickConnect('deploy@10.0.4.11:0')).toEqual({ ok: false, error: 'quick-error-port' });
    expect(parseQuickConnect('deploy@10.0.4.11:65536')).toEqual({ ok: false, error: 'quick-error-port' });
    expect(parseQuickConnect('deploy@10.0.4.11:65535')).toEqual({ ok: true, target: expect.objectContaining({ port: 65535 }) });
  });
});

describe('quick connect address formatting', () => {
  it('writes the address back in the form the user types, and parses to the same target', () => {
    const cases = ['deploy@10.0.4.11', 'ops@build.lan:2222', 'root@[2001:db8::1]:2200'];
    for (const text of cases) {
      const parsed = parseQuickConnect(text);
      expect(parsed.ok).toBe(true);
      if (!parsed.ok) continue;
      expect(formatQuickTarget(parsed.target)).toBe(text);
    }
  });

  it('leaves the port out when it is 22', () => {
    expect(formatQuickTarget({ username: 'deploy', hostname: '10.0.4.11', port: 22 })).toBe('deploy@10.0.4.11');
  });
});
