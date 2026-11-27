// The xterm theme, read from the terminal tokens (docs/design/tokens.json, color.<theme>.terminal). The values live in
// the CSS custom properties that gen-tokens writes, so the terminal follows the active theme and no color is written
// in code. A missing property falls back to the xterm default.
import type { ITheme } from '@xterm/xterm';

const ANSI_NAMES = [
  'black',
  'red',
  'green',
  'yellow',
  'blue',
  'magenta',
  'cyan',
  'white',
  'bright-black',
  'bright-red',
  'bright-green',
  'bright-yellow',
  'bright-blue',
  'bright-magenta',
  'bright-cyan',
  'bright-white',
] as const;

const ANSI_KEYS = [
  'black',
  'red',
  'green',
  'yellow',
  'blue',
  'magenta',
  'cyan',
  'white',
  'brightBlack',
  'brightRed',
  'brightGreen',
  'brightYellow',
  'brightBlue',
  'brightMagenta',
  'brightCyan',
  'brightWhite',
] as const;

function readVar(name: string, root: HTMLElement = document.documentElement): string | undefined {
  const value = getComputedStyle(root).getPropertyValue(name).trim();
  return value === '' ? undefined : value;
}

/**
 * The terminal font, from the monoTerminal type token (13 px over 18 px, docs/DESIGN.md section 4). A missing
 * property falls back to 13 px and a ratio of 18 over 13, so the terminal still renders in a test page.
 */
export function readTerminalFont(root: HTMLElement = document.documentElement): {
  fontFamily: string;
  fontSize: number;
  lineHeight: number;
} {
  const fontFamily = readVar('--font-mono', root) ?? 'monospace';
  const size = Number.parseFloat(readVar('--type-mono-terminal-size', root) ?? '') || 13;
  const line = Number.parseFloat(readVar('--type-mono-terminal-line-height', root) ?? '') || 18;
  return { fontFamily, fontSize: size, lineHeight: line / size };
}

export function readTerminalTheme(root: HTMLElement = document.documentElement): ITheme {
  const read = (name: string): string | undefined => readVar(name, root);
  const theme: ITheme = {
    background: read('--color-terminal-background'),
    foreground: read('--color-terminal-foreground'),
    cursor: read('--color-terminal-cursor'),
    selectionBackground: read('--color-terminal-selection'),
  };
  ANSI_NAMES.forEach((name, index) => {
    const key = ANSI_KEYS[index];
    if (key) theme[key] = read(`--color-terminal-ansi-${name}`);
  });
  return theme;
}
