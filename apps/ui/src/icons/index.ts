// In-app icon set. Each icon is a 24 x 24 SVG that draws with currentColor.
// Sources and rules: docs/brand/icons-ui.md. Check: pnpm check:icons (apps/ui).
// Import with the ?raw suffix so Vite inlines the markup as a string.
import activity from './activity.svg?raw';
import alert from './alert.svg?raw';
import arrowDown from './arrow-down.svg?raw';
import arrowLeft from './arrow-left.svg?raw';
import arrowRight from './arrow-right.svg?raw';
import arrowUp from './arrow-up.svg?raw';
import bolt from './bolt.svg?raw';
import check from './check.svg?raw';
import chevronDown from './chevron-down.svg?raw';
import chevronRight from './chevron-right.svg?raw';
import clock from './clock.svg?raw';
import close from './close.svg?raw';
import command from './command.svg?raw';
import copy from './copy.svg?raw';
import download from './download.svg?raw';
import folder from './folder.svg?raw';
import host from './host.svg?raw';
import key from './key.svg?raw';
import knownHosts from './known-hosts.svg?raw';
import lock from './lock.svg?raw';
import menu from './menu.svg?raw';
import more from './more.svg?raw';
import panelRight from './panel-right.svg?raw';
import plus from './plus.svg?raw';
import portForward from './port-forward.svg?raw';
import reconnect from './reconnect.svg?raw';
import search from './search.svg?raw';
import settings from './settings.svg?raw';
import sftp from './sftp.svg?raw';
import shield from './shield.svg?raw';
import snippet from './snippet.svg?raw';
import statusDot from './status-dot.svg?raw';
import statusDotOffline from './status-dot-offline.svg?raw';
import terminal from './terminal.svg?raw';
import unlock from './unlock.svg?raw';
import upload from './upload.svg?raw';
import xCircle from './x-circle.svg?raw';

export const icons = {
  activity: activity,
  alert: alert,
  'arrow-down': arrowDown,
  'arrow-left': arrowLeft,
  'arrow-right': arrowRight,
  'arrow-up': arrowUp,
  bolt: bolt,
  check: check,
  'chevron-down': chevronDown,
  'chevron-right': chevronRight,
  clock: clock,
  close: close,
  command: command,
  copy: copy,
  download: download,
  folder: folder,
  host: host,
  key: key,
  'known-hosts': knownHosts,
  lock: lock,
  menu: menu,
  more: more,
  'panel-right': panelRight,
  plus: plus,
  'port-forward': portForward,
  reconnect: reconnect,
  search: search,
  settings: settings,
  sftp: sftp,
  shield: shield,
  snippet: snippet,
  'status-dot': statusDot,
  'status-dot-offline': statusDotOffline,
  terminal: terminal,
  unlock: unlock,
  upload: upload,
  'x-circle': xCircle,
} as const;

export type IconName = keyof typeof icons;

export const iconNames = Object.keys(icons) as IconName[];
