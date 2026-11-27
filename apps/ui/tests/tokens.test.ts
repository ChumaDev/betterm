import { describe, expect, it } from 'vitest';
import tokensJson from '../../../docs/design/tokens.json?raw';
import tokensCss from '../src/styles/tokens.css?raw';
import appCss from '../src/styles/app.css?raw';
import { declaredNames, kebab, renderTokensCss } from '../scripts/lib/tokens.mjs';

// Every .tsx file under src, as text. Components must draw colors from tokens, so none may carry a literal.
const componentSources = import.meta.glob('../src/**/*.tsx', { query: '?raw', import: 'default', eager: true }) as Record<
  string,
  string
>;

const COLOR_LITERAL = /#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/;

describe('token generator', () => {
  it('matches the committed stylesheet, so pnpm check:tokens passes', () => {
    expect(renderTokensCss(tokensJson)).toBe(tokensCss);
  });

  it('makes dark the default theme and redefines the colors for light', () => {
    expect(tokensCss).toContain(':root {\n  color-scheme: dark;');
    expect(tokensCss).toContain(":root[data-theme='light'] {\n  color-scheme: light;");
    const light = tokensCss.slice(tokensCss.indexOf(":root[data-theme='light']"));
    expect(light).toContain('--color-bg-0: #E6E9EE;');
    expect(light).toContain('--color-accent-default: #A94A17;');
    expect(light).toContain('--elevation-1: 0 4px 12px rgba(16, 24, 40, 0.10);');
  });

  it('declares the terminal palette and the focus ring as custom properties', () => {
    const names = declaredNames(tokensCss);
    expect(names).toContain('--color-terminal-background');
    expect(names).toContain('--color-terminal-ansi-bright-white');
    expect(names).toContain('--color-terminal-selection');
    expect(names).toContain('--focus-ring-width');
    expect(names).toContain('--type-mono-terminal-size');
    expect(tokensCss).toContain('--type-mono-terminal-size: 13px;');
    expect(tokensCss).toContain('--layout-sidebar-width: 260px;');
    expect(tokensCss).toContain('--icon-stroke-width: 1.5;');
  });

  it('uses unitless values for weights and grid, px for sizes, and ms for durations', () => {
    expect(tokensCss).toContain('--type-display-weight: 600;');
    expect(tokensCss).toContain('--icon-grid: 24;');
    expect(tokensCss).toContain('--motion-duration-fast: 120ms;');
    expect(tokensCss).toContain('--space-4: 16px;');
  });

  it('converts camelCase keys to kebab-case', () => {
    expect(kebab('brightBlack')).toBe('bright-black');
    expect(kebab('lineHeight')).toBe('line-height');
    expect(kebab('sidebarWidth')).toBe('sidebar-width');
  });

  it('refuses a token file whose default theme is not dark', () => {
    const tokens = JSON.parse(tokensJson) as { defaultTheme: string };
    expect(() => renderTokensCss(JSON.stringify({ ...tokens, defaultTheme: 'light' }))).toThrow(/must be "dark"/);
  });
});

describe('colors come from tokens only', () => {
  it('has no color literal in the app stylesheet', () => {
    expect(appCss.match(COLOR_LITERAL)).toBeNull();
  });

  it('has no color literal in any component source', () => {
    const offenders = Object.entries(componentSources)
      .filter(([, source]) => COLOR_LITERAL.test(source))
      .map(([path]) => path);
    expect(offenders).toEqual([]);
  });

  it('reads the xterm theme from the terminal token properties', () => {
    const terminalTheme = import.meta.glob('../src/components/terminalTheme.ts', {
      query: '?raw',
      import: 'default',
      eager: true,
    }) as Record<string, string>;
    const source = Object.values(terminalTheme)[0] ?? '';
    expect(source).toContain("'--color-terminal-background'");
    expect(source).toContain("'--color-terminal-selection'");
    expect(source).toContain("`--color-terminal-ansi-${name}`");
    expect(Object.keys(componentSources).length).toBeGreaterThan(5);
  });
});
