// Routes session output to the terminal that shows it. Output can arrive before a terminal attaches (for example while
// a tab is still connecting), so the bytes wait here, up to a cap, and flush when the terminal attaches.

export type OutputSink = (bytes: Uint8Array) => void;

/** Bytes kept for a session that has no terminal attached. The oldest chunks go first past this cap. */
const MAX_BUFFERED_BYTES = 1024 * 1024;

export class SessionIO {
  private readonly sinks = new Map<string, OutputSink>();
  private readonly buffers = new Map<string, { chunks: Uint8Array[]; size: number }>();

  push(sessionId: string, bytes: Uint8Array): void {
    const sink = this.sinks.get(sessionId);
    if (sink) {
      sink(bytes);
      return;
    }
    const buffer = this.buffers.get(sessionId) ?? { chunks: [], size: 0 };
    buffer.chunks.push(bytes);
    buffer.size += bytes.length;
    while (buffer.size > MAX_BUFFERED_BYTES && buffer.chunks.length > 1) {
      const dropped = buffer.chunks.shift();
      buffer.size -= dropped?.length ?? 0;
    }
    this.buffers.set(sessionId, buffer);
  }

  /** Attaches a sink, replays what was buffered, and returns the function that detaches it. */
  attach(sessionId: string, sink: OutputSink): () => void {
    const buffer = this.buffers.get(sessionId);
    this.buffers.delete(sessionId);
    this.sinks.set(sessionId, sink);
    for (const chunk of buffer?.chunks ?? []) sink(chunk);
    return () => {
      if (this.sinks.get(sessionId) === sink) this.sinks.delete(sessionId);
    };
  }

  /** The number of bytes waiting for a terminal. Used by the tests. */
  bufferedBytes(sessionId: string): number {
    return this.buffers.get(sessionId)?.size ?? 0;
  }
}
