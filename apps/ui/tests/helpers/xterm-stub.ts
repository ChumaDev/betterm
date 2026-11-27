// A stand-in for xterm in jsdom, which has no canvas and no layout. It records what the component sends to it, so the
// tests can check input and output without a real terminal. Tests reach it through vi.mock('@xterm/xterm').

export const stubInstances: StubTerminal[] = [];

export class StubTerminal {
  cols = 80;
  rows = 24;
  readonly options: Record<string, unknown>;
  readonly written: Uint8Array[] = [];
  focused = false;
  disposed = false;
  private readonly dataListeners = new Set<(data: string) => void>();

  constructor(options: Record<string, unknown> = {}) {
    this.options = options;
    stubInstances.push(this);
  }

  loadAddon(): void {}

  open(_element: HTMLElement): void {}

  write(data: Uint8Array | string): void {
    this.written.push(typeof data === 'string' ? new TextEncoder().encode(data) : data);
  }

  focus(): void {
    this.focused = true;
  }

  resize(cols: number, rows: number): void {
    this.cols = cols;
    this.rows = rows;
  }

  onData(listener: (data: string) => void): { dispose: () => void } {
    this.dataListeners.add(listener);
    return { dispose: () => this.dataListeners.delete(listener) };
  }

  /** Simulates a keypress that xterm would report. */
  emitData(data: string): void {
    for (const listener of this.dataListeners) listener(data);
  }

  dispose(): void {
    this.disposed = true;
  }
}

export class StubFitAddon {
  activate(): void {}
  dispose(): void {}
  proposeDimensions(): { cols: number; rows: number } {
    return { cols: 100, rows: 30 };
  }
}
