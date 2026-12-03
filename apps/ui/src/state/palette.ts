// The command palette's items and filter (docs/DESIGN.md section 5.11). The filter is pure: the component passes the
// localized titles in, and gets back the items in display order with the best matches first inside each group. The
// action list is built here too, so a test can check what the palette offers.
import { shortcutLabel, type Platform, type ShortcutAction } from './shortcuts';

export type PaletteAction =
  | 'new-host'
  | 'new-tab'
  | 'quick-connect'
  | 'edit-host'
  | 'close-tab'
  | 'reconnect'
  | 'settings'
  | 'toggle-sidebar';

export type PaletteItem =
  | { kind: 'host'; id: string; hostId: string; title: string; subtitle: string }
  | {
      kind: 'action';
      id: string;
      action: PaletteAction;
      title: string;
      subtitle?: string;
      presetName?: string;
      /** The shortcut shown beside the action, or null when it has none. */
      shortcut?: string | null;
    };

/** The shortcut each palette action runs, when it has one. Quick connect has none. */
const ACTION_SHORTCUT: Record<PaletteAction, ShortcutAction | null> = {
  'new-host': { type: 'new-host' },
  'new-tab': { type: 'new-tab' },
  'quick-connect': null,
  'edit-host': null,
  'close-tab': { type: 'close-tab' },
  reconnect: { type: 'reconnect' },
  settings: { type: 'settings' },
  // The sidebar can be hidden with no button in view, so the palette is the way back.
  'toggle-sidebar': { type: 'toggle-sidebar' },
};

export interface PaletteActionContext {
  /** The localized title of each action. */
  titles: Record<PaletteAction, string>;
  /** True when a tab is active. Close tab needs one. */
  hasTab: boolean;
  /** True when the active tab has failed or closed. Reconnect is offered only then. */
  tabFailed: boolean;
  /** True when the active tab's host is saved, so Edit host has a host to edit. Off by default. */
  hostEditable?: boolean;
  platform: Platform;
}

/** The actions the palette lists when the query is empty, in the order the palette shows them. */
export function paletteActionItems(context: PaletteActionContext): PaletteItem[] {
  const make = (action: PaletteAction): PaletteItem => {
    const shortcut = ACTION_SHORTCUT[action];
    return {
      kind: 'action',
      id: action,
      action,
      title: context.titles[action],
      shortcut: shortcut ? shortcutLabel(shortcut, context.platform) : null,
    };
  };
  const items: PaletteItem[] = [make('new-host'), make('new-tab'), make('quick-connect')];
  if (context.hostEditable) items.push(make('edit-host'));
  if (context.hasTab) items.push(make('close-tab'));
  if (context.hasTab && context.tabFailed) items.push(make('reconnect'));
  items.push(make('settings'));
  items.push(make('toggle-sidebar'));
  return items;
}

export type PaletteScope = 'all' | 'hosts' | 'actions';

export interface ParsedQuery {
  scope: PaletteScope;
  terms: string[];
}

/** `>` limits results to actions and `@` to hosts, as the design describes. The rest of the query is the search. */
export function parseQuery(raw: string): ParsedQuery {
  let text = raw.trimStart();
  let scope: PaletteScope = 'all';
  if (text.startsWith('>')) {
    scope = 'actions';
    text = text.slice(1);
  } else if (text.startsWith('@')) {
    scope = 'hosts';
    text = text.slice(1);
  }
  const terms = text.toLowerCase().split(/\s+/).filter((term) => term !== '');
  return { scope, terms };
}

/** 0 when the title starts with the term, 1 when a title word does, 2 when the title contains it, 3 for the subtitle. */
function rankTerm(item: PaletteItem, term: string): number | null {
  const title = item.title.toLowerCase();
  if (title.startsWith(term)) return 0;
  if (title.split(/[\s-]+/).some((word) => word.startsWith(term))) return 1;
  if (title.includes(term)) return 2;
  if ((item.subtitle ?? '').toLowerCase().includes(term)) return 3;
  return null;
}

/** The score of an item for a query: the worst rank among the terms. Null when some term does not match. */
function scoreItem(item: PaletteItem, terms: readonly string[]): number | null {
  let worst = 0;
  for (const term of terms) {
    const rank = rankTerm(item, term);
    if (rank === null) return null;
    worst = Math.max(worst, rank);
  }
  return worst;
}

/**
 * Filters and ranks the items. Hosts come before actions. Inside each group, a lower score comes first and the input
 * order breaks ties. An empty query returns every item in that scope, in input order.
 */
export function filterPaletteItems(items: readonly PaletteItem[], raw: string): PaletteItem[] {
  const { scope, terms } = parseQuery(raw);
  const inScope = items.filter((item) => {
    if (scope === 'hosts') return item.kind === 'host';
    if (scope === 'actions') return item.kind === 'action';
    return true;
  });
  const scored: Array<{ item: PaletteItem; score: number; order: number; group: number }> = [];
  inScope.forEach((item, order) => {
    const score = scoreItem(item, terms);
    if (score === null) return;
    scored.push({ item, score, order, group: item.kind === 'host' ? 0 : 1 });
  });
  scored.sort((a, b) => a.group - b.group || a.score - b.score || a.order - b.order);
  return scored.map((entry) => entry.item);
}

export interface TextSegment {
  text: string;
  match: boolean;
}

/** Splits a title into runs, marking the parts that match a search term. Used to accent the matched text. */
export function highlightSegments(title: string, raw: string): TextSegment[] {
  const { terms } = parseQuery(raw);
  if (terms.length === 0) return [{ text: title, match: false }];
  const lower = title.toLowerCase();
  const marked = new Array<boolean>(title.length).fill(false);
  for (const term of terms) {
    let from = 0;
    while (from < lower.length) {
      const at = lower.indexOf(term, from);
      if (at === -1) break;
      for (let i = at; i < at + term.length; i += 1) marked[i] = true;
      from = at + term.length;
    }
  }
  const segments: TextSegment[] = [];
  let start = 0;
  for (let i = 1; i <= title.length; i += 1) {
    if (i === title.length || marked[i] !== marked[start]) {
      segments.push({ text: title.slice(start, i), match: marked[start] ?? false });
      start = i;
    }
  }
  return segments;
}
