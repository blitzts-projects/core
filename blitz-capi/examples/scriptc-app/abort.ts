/// <reference path="./blitz.d.ts" />
//! AbortController / AbortSignal for `fetch()` cancellation.

/** Error thrown when an aborted signal is passed to `fetch` or `throwIfAborted`. */
export class AbortError extends Error {
  readonly name: string = "AbortError";
  constructor(message: string = "The operation was aborted.") {
    super(message);
  }
}

export function isAbortError(err: unknown): boolean {
  return err instanceof AbortError || (err instanceof Error && err.name === "AbortError");
}

/** Web-style cancellation signal with synchronous `abort` event dispatch. */
export class AbortSignal {
  private _aborted: boolean = false;
  private _reason: unknown = undefined;
  private listeners: (() => void)[] = [];
  onabort: ((signal: AbortSignal) => void) | null = null;

  get aborted(): boolean {
    return this._aborted;
  }
  get reason(): unknown {
    return this._reason;
  }

  addEventListener(type: string, listener: () => void): void {
    if (type !== "abort") return;
    this.listeners.push(listener);
  }
  removeEventListener(type: string, listener: () => void): void {
    if (type !== "abort") return;
    const kept: (() => void)[] = [];
    for (let i = 0; i < this.listeners.length; i++) {
      if (this.listeners[i] !== listener) kept.push(this.listeners[i]);
    }
    this.listeners = kept;
  }
  throwIfAborted(): void {
    if (this._aborted) throw this._reason;
  }

  /** @internal Transition to aborted and notify listeners synchronously. */
  _fireAbort(reason: unknown): void {
    if (this._aborted) return;
    this._aborted = true;
    this._reason = reason;
    const onabort = this.onabort;
    if (onabort !== null) onabort(this);
    const copy = this.listeners.slice();
    for (let i = 0; i < copy.length; i++) copy[i]();
    this.listeners = [];
  }

  static abort(reason?: unknown): AbortSignal {
    const signal = new AbortSignal();
    signal._fireAbort(reason === undefined ? new AbortError() : reason);
    return signal;
  }

  static timeout(ms: number): AbortSignal {
    const signal = new AbortSignal();
    setTimeout(() => {
      signal._fireAbort(new AbortError("The operation timed out."));
    }, ms);
    return signal;
  }
}

/** Create a signal and abort it via `controller.abort(reason?)`. */
export class AbortController {
  readonly signal: AbortSignal;
  constructor() {
    this.signal = new AbortSignal();
  }
  abort(reason?: unknown): void {
    this.signal._fireAbort(reason === undefined ? new AbortError() : reason);
  }
}
