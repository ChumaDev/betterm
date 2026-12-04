// The fork types of the IPC contract (ADR 0007): a forked item, and each head of one as the review shows it. A review
// holds no secret value. A secret field is named in `secretFields`, and its value stays in the core. `types.ts` re-exports
// them, so the rest of the UI imports them from there.

/** The kind of a forked item. It is a kebab-case string on the wire, as the core serializes it. */
export type ForkKind =
  | 'group'
  | 'host'
  | 'identity'
  | 'ssh-key'
  | 'snippet'
  | 'known-host'
  | 'port-forward'
  | 'setting';

/** A forked item in the list of forks. Its id is a UUID string. */
export interface ForkSummary {
  itemId: string;
  kind: ForkKind;
}

/** One field that is not secret: its name, and its value as text. */
export interface ForkField {
  name: string;
  value: string;
}

/**
 * One head of a forked item, which is one version of it. A deletion has `deleted` set and no fields. The head id is what
 * resolveFork takes back.
 */
export interface ForkHeadView {
  headId: string;
  deleted: boolean;
  fields: ForkField[];
  /** The names of the secret fields this head holds. Their values are not in the review. */
  secretFields: string[];
}

/** A forked item with each of its heads, in head id order. */
export interface ForkReview {
  kind: ForkKind;
  heads: ForkHeadView[];
}
