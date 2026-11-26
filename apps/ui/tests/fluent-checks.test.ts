import { describe, expect, it } from 'vitest';
import {
  checkLocales,
  collectMessages,
  parseFtl,
  pseudolocalize,
  renderMessagesModule,
} from '../scripts/lib/fluent.mjs';
import enSource from '../src/locales/en-US/app.ftl?raw';
import ruSource from '../src/locales/ru/app.ftl?raw';
import enXaSource from '../src/locales/en-XA/app.ftl?raw';
import generatedSource from '../src/i18n/messages.gen.ts?raw';

const PLAIN_EN = 'greeting = Hello { $name }\n';
const PLAIN_RU = 'greeting = Привет, { $name }\n';

describe('checkLocales on the committed files', () => {
  it('passes for en-US, ru, en-XA and the generated module', () => {
    expect(checkLocales({ enSource, ruSource, genSource: generatedSource, enXaSource })).toEqual([]);
  });
});

describe('checkLocales message IDs', () => {
  it('reports an ID that ru lacks', () => {
    const errors = checkLocales({ enSource: PLAIN_EN + 'bye = Bye\n', ruSource: PLAIN_RU });
    expect(errors).toEqual(['ru is missing "bye", which en-US defines']);
  });

  it('reports an ID that ru defines alone', () => {
    const errors = checkLocales({ enSource: PLAIN_EN, ruSource: PLAIN_RU + 'bye = Пока\n' });
    expect(errors).toEqual(['ru defines "bye", which en-US does not define']);
  });
});

describe('checkLocales placeholders', () => {
  it('reports a placeholder that en-US uses and ru does not', () => {
    const errors = checkLocales({ enSource: PLAIN_EN, ruSource: 'greeting = Привет\n' });
    expect(errors).toEqual(['"greeting": {$name} is in en-US but not in ru']);
  });

  it('reports a placeholder that ru uses and en-US does not', () => {
    const errors = checkLocales({ enSource: 'greeting = Hello\n', ruSource: PLAIN_RU });
    expect(errors).toEqual(['"greeting": {$name} is in ru but not in en-US']);
  });
});

describe('checkLocales plural selectors', () => {
  const enPlural = 'items = { $count ->\n    [one] { NUMBER($count) } item\n   *[other] { NUMBER($count) } items\n}\n';

  it('reports an en-US plural selector that ru writes as plain text', () => {
    const errors = checkLocales({ enSource: enPlural, ruSource: 'items = Элементы\n' });
    expect(errors).toContain('"items": en-US has 1 plural selector(s) and ru has 0');
  });

  it('reports the CLDR forms that ru does not cover', () => {
    const ruTwoForms =
      'items = { $count ->\n    [one] { NUMBER($count) } элемент\n   *[other] { NUMBER($count) } элементов\n}\n';
    const errors = checkLocales({ enSource: enPlural, ruSource: ruTwoForms });
    expect(errors).toEqual(['"items": the ru plural selector has no [few] or [many] form']);
  });

  it('accepts a ru plural selector that has all four CLDR forms', () => {
    const ruFull =
      'items = { $count ->\n' +
      '    [one] { NUMBER($count) } элемент\n' +
      '    [few] { NUMBER($count) } элемента\n' +
      '    [many] { NUMBER($count) } элементов\n' +
      '   *[other] { NUMBER($count) } элемента\n' +
      '}\n';
    expect(checkLocales({ enSource: enPlural, ruSource: ruFull })).toEqual([]);
  });

  it('reports a plural form that the locale never selects', () => {
    const enWithZero =
      'items = { $count ->\n    [zero] none\n    [one] { NUMBER($count) } item\n   *[other] { NUMBER($count) } items\n}\n';
    const errors = checkLocales({ enSource: enWithZero, ruSource: enWithZero });
    expect(errors.join('\n')).toContain('the en-US plural selector has [zero], which en-US never selects');
  });
});

describe('checkLocales generated files', () => {
  it('flags a generated module that differs from en-US', () => {
    const errors = checkLocales({ enSource: PLAIN_EN, ruSource: PLAIN_RU, genSource: '// stale\n' });
    expect(errors).toEqual([
      'src/i18n/messages.gen.ts is out of date. Run pnpm gen:messages and commit the result.',
    ]);
  });

  it('flags a missing generated module', () => {
    const errors = checkLocales({ enSource: PLAIN_EN, ruSource: PLAIN_RU, genSource: '' });
    expect(errors).toHaveLength(1);
    expect(errors[0]).toContain('messages.gen.ts is out of date');
  });

  it('flags an en-XA file that differs from en-US', () => {
    const errors = checkLocales({ enSource: PLAIN_EN, ruSource: PLAIN_RU, enXaSource: 'stale' });
    expect(errors).toEqual([
      'src/locales/en-XA/app.ftl is out of date. Run pnpm gen:pseudo and commit the result.',
    ]);
  });
});

describe('checkLocales parse errors', () => {
  it('reports a ru file that does not parse, without throwing', () => {
    const errors = checkLocales({ enSource: PLAIN_EN, ruSource: 'greeting = { $name\n' });
    expect(errors).toHaveLength(1);
    expect(errors[0]).toContain('ru/app.ftl does not parse');
  });

  it('reports a duplicate ID in en-US', () => {
    const errors = checkLocales({ enSource: PLAIN_EN + PLAIN_EN, ruSource: PLAIN_RU });
    expect(errors).toContain('en-US defines "greeting" more than once');
  });
});

describe('renderMessagesModule', () => {
  it('types a plural count as number and a text placeholder as string', () => {
    const output = renderMessagesModule(enSource);
    expect(output).toContain('"sync-pending-count": { count: number };');
    expect(output).toContain('"host-key-changed-title": { host: string };');
    expect(output).toContain('"lock-title": Record<never, never>;');
  });

  it('lists every en-US message in MESSAGE_IDS', () => {
    const output = renderMessagesModule(enSource);
    const ids = [...collectMessages(parseFtl(enSource, 'en-US')).messages.keys()].sort();
    for (const id of ids) expect(output).toContain(`  ${JSON.stringify(id)},`);
  });

  it('matches the committed messages.gen.ts', () => {
    expect(renderMessagesModule(enSource)).toBe(generatedSource);
  });

  it('rejects a message ID that is not lowercase', () => {
    expect(() => renderMessagesModule('Lock-title = Locked\n')).toThrow(/lowercase with hyphens/);
  });

  it('rejects a placeholder that is not camelCase', () => {
    expect(() => renderMessagesModule('lock-title = { $Host_name }\n')).toThrow(/camelCase/);
  });
});

describe('pseudolocalize', () => {
  it('keeps every message ID and every placeholder', () => {
    const en = collectMessages(parseFtl(enSource, 'en-US')).messages;
    const xa = collectMessages(parseFtl(enXaSource, 'en-XA')).messages;
    expect([...xa.keys()]).toEqual([...en.keys()]);
    expect(enXaSource).toContain('{ $host }');
    expect(enXaSource).toContain('{ $savedDate }');
    expect(enXaSource).toContain('{ NUMBER($count) }');
  });

  it('wraps each value in brackets and lengthens it', () => {
    const output = pseudolocalize('hello = Hello there\n');
    const pattern = collectMessages(parseFtl(output, 'en-XA')).messages.get('hello');
    const text = pattern.elements.map((element: { value?: string }) => element.value ?? '').join('');
    expect(text.startsWith('[')).toBe(true);
    expect(text.endsWith(']')).toBe(true);
    expect(text.length).toBeGreaterThan('[Hello there]'.length);
    expect(text).not.toContain('Hello');
  });

  it('accents the letters it transforms', () => {
    expect(pseudolocalize('hello = Hello\n')).toContain('[Ĥéļļö');
  });
});
