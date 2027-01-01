/// <reference path="./blitz.d.ts" />
//! Statically compiled MessageChannel / MessagePort for scriptc.
//!
//! scriptc 0.6.1's runtime archive contains dynamic global constructors for
//! `MessageChannel` / `MessagePort`, but its compiler frontend does not lower the
//! `MessageChannel` identifier: `new MessageChannel()` emits
//! `scr_undef_global_read("MessageChannel")` and throws `ReferenceError` at
//! startup while `typeof MessageChannel` is statically folded to `"function"`.
//!
//! This module provides a precompiled, statically typed implementation with the
//! browser contract (async delivery, `onmessage`, `addEventListener` / `once` /
//! `removeEventListener`, `close`, bidirectional ports). Consumers can import it
//! directly, and `globals.ts` installs it on `globalThis` so unmodified
//! third-party code can keep using the bare `MessageChannel` global.

import { MessageEvent as DomMessageEvent } from "./events.ts";

export type MessageListener = (event: DomMessageEvent) => void;

export interface MessageListenerOptions {
  once?: boolean;
}

export interface MessagePortLike {
  onmessage: MessageListener | null;
  onmessageerror: MessageListener | null;
  postMessage(message: unknown, transfer?: unknown): void;
  addEventListener(
    type: string,
    listener: MessageListener,
    options?: boolean | MessageListenerOptions,
  ): void;
  removeEventListener(type: string, listener?: MessageListener): void;
  start(): void;
  close(): void;
}

export interface MessageChannelLike {
  readonly port1: MessagePortLike;
  readonly port2: MessagePortLike;
}

export type MessagePortConstructor = new () => MessagePortLike;
export type MessageChannelConstructor = new () => MessageChannelLike;

interface ListenerEntry {
  listener: MessageListener;
  once: boolean;
}

export class BlitzMessagePort implements MessagePortLike {
  onmessage: MessageListener | null = null;
  onmessageerror: MessageListener | null = null;
  /** The connected peer port; cleared on close(). */
  peer: BlitzMessagePort | null = null;
  private closed = false;
  private listeners: ListenerEntry[] = [];

  postMessage(message: unknown, transfer?: unknown): void {
    const peer = this.peer;
    if (this.closed || peer === null || peer.closed) return;
    // Browser MessageChannel delivery is a macrotask, not a microtask.
    setTimeout(() => {
      peer.deliver(message);
    }, 0);
  }

  addEventListener(
    type: string,
    listener: MessageListener,
    options?: boolean | MessageListenerOptions,
  ): void {
    if (type !== "message") return;
    const once = typeof options === "object" && options !== null && options.once === true;
    this.listeners.push({ listener, once });
  }

  removeEventListener(type: string, listener?: MessageListener): void {
    if (type !== "message") return;
    if (listener === undefined) {
      this.listeners = [];
      return;
    }
    const kept: ListenerEntry[] = [];
    for (let i = 0; i < this.listeners.length; i++) {
      const entry = this.listeners[i];
      if (entry.listener !== listener) kept.push(entry);
    }
    this.listeners = kept;
  }

  start(): void {
    // Delivery is driven by postMessage; no separate start pump is needed.
  }

  close(): void {
    this.closed = true;
    this.peer = null;
    this.listeners = [];
    this.onmessage = null;
    this.onmessageerror = null;
  }

  private deliver(data: unknown): void {
    if (this.closed) return;
    const event = new DomMessageEvent("message", { data });
    event.target = this;
    event.currentTarget = this;
    if (this.onmessage !== null) this.onmessage(event);
    const snapshot = this.listeners;
    this.listeners = [];
    for (let i = 0; i < snapshot.length; i++) {
      const entry = snapshot[i];
      if (!entry.once) this.listeners.push(entry);
      entry.listener(event);
    }
  }
}

export class BlitzMessageChannel implements MessageChannelLike {
  readonly port1: BlitzMessagePort;
  readonly port2: BlitzMessagePort;
  constructor() {
    const p1 = new BlitzMessagePort();
    const p2 = new BlitzMessagePort();
    p1.peer = p2;
    p2.peer = p1;
    this.port1 = p1;
    this.port2 = p2;
  }
}

export const MessageChannel: MessageChannelConstructor = BlitzMessageChannel;
export const MessagePort: MessagePortConstructor = BlitzMessagePort;
