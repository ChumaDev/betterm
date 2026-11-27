// Fixtures for the component and app tests. They describe the demo hosts of the mock backend and hold no secret.
import type { HostView } from '../../src/api/types';
import type { Tab, TabStatus } from '../../src/state/tabs';

export const DEMO_HOSTS: HostView[] = [
  {
    id: 'demo-api-01',
    name: 'api-01',
    group: 'Production',
    hostname: '10.0.4.11',
    port: 22,
    username: 'deploy',
    authKind: 'key',
    tags: ['web'],
  },
  {
    id: 'demo-pi-nas',
    name: 'pi-nas',
    group: 'Home lab',
    hostname: '192.168.1.20',
    port: 22,
    username: 'admin',
    authKind: 'password',
    tags: ['storage'],
  },
  {
    id: 'demo-build-01',
    name: 'build-01',
    group: null,
    hostname: '10.0.4.40',
    port: 22,
    username: 'deploy',
    authKind: 'password',
    tags: ['ci'],
  },
];

export function tab(overrides: Partial<Tab> & { status?: TabStatus } = {}): Tab {
  return {
    id: 't1',
    hostId: 'demo-api-01',
    hostName: 'api-01',
    sessionId: null,
    status: 'connecting',
    errorCode: null,
    connectedAt: null,
    activity: false,
    size: null,
    ...overrides,
  };
}
