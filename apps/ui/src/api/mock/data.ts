// The fixed demo hosts and the ssh config entries the mock uses. Nothing here is a secret.
import type { HostView } from '../types';

export const DEMO_HOSTS: ReadonlyArray<{ view: HostView; trusted: boolean }> = [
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

export const SSH_CONFIG_NEW_HOSTS: ReadonlyArray<Pick<HostView, 'name' | 'hostname' | 'port' | 'username'>> = [
  { name: 'staging-web', hostname: '10.0.7.21', port: 22, username: 'deploy' },
  { name: 'db-replica', hostname: '10.0.5.44', port: 2222, username: 'postgres' },
];

export const SSH_CONFIG_SKIPPED: ReadonlyArray<{ alias: string; reason: string }> = [
  { alias: 'legacy-bastion', reason: 'passphrase-protected-key' },
];

export const MOCK_MODIFIED_MS = Date.UTC(2026, 10, 20, 9, 30);
