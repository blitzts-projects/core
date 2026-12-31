//! Observers and responsive media queries over the Blitz DOM C ABI.
//!
//! All four are driven by the engine's `requestAnimationFrame` clock, so they
//! require no extra Rust ABI: the host drives frames through
//! `blitz_document_resolve` / `blitz_window_run_animation_frame`.

import {
  BlitzElement,
  BlitzEvent,
  BlitzNode,
  DOMRect,
  cancelAnimationFrame,
  hasAncestor,
  requestAnimationFrame,
  window,
  wrapNode,
} from "./dom.ts";
import {
  MUTATION_ATTRIBUTES,
  MUTATION_CHARACTER_DATA,
  MUTATION_CHILD_LIST,
  addMutationHook,
  removeMutationHook,
  type MutationRecord as RawMutationRecord,
} from "./mutations.ts";

export {
  MUTATION_ATTRIBUTES,
  MUTATION_CHARACTER_DATA,
  MUTATION_CHILD_LIST,
};

export interface ResizeObserverEntry {
  target: BlitzElement;
  contentRect: DOMRect;
}

export type ResizeObserverCallback = (
  entries: ResizeObserverEntry[],
  observer: ResizeObserver,
) => void;

export class ResizeObserver {
  private callback: ResizeObserverCallback;
  private targets: BlitzElement[];
  private sizes: Map<BlitzElement, string>;
  private rafId: number;
  private disposed: boolean;

  constructor(callback: ResizeObserverCallback) {
    this.callback = callback;
    this.targets = [];
    this.sizes = new Map<BlitzElement, string>();
    this.rafId = 0;
    this.disposed = false;
  }

  observe(target: BlitzElement): void {
    for (let i = 0; i < this.targets.length; i++) {
      if (this.targets[i] === target) return;
    }
    this.targets.push(target);
    const rect = target.getBoundingClientRect();
    this.sizes.set(target, this.rectKey(rect));
    this.schedule();
  }

  unobserve(target: BlitzElement): void {
    const kept: BlitzElement[] = [];
    for (let i = 0; i < this.targets.length; i++) {
      if (this.targets[i] !== target) kept.push(this.targets[i]);
    }
    this.targets = kept;
    this.sizes.delete(target);
  }

  disconnect(): void {
    this.disposed = true;
    if (this.rafId !== 0) cancelAnimationFrame(this.rafId);
    this.rafId = 0;
    this.targets = [];
    this.sizes.clear();
  }

  private rectKey(rect: DOMRect): string {
    return rect.width.toString() + "x" + rect.height.toString();
  }

  private schedule(): void {
    if (this.disposed || this.rafId !== 0 || this.targets.length === 0) return;
    const self = this;
    this.rafId = requestAnimationFrame(() => {
      self.rafId = 0;
      self.poll();
    });
  }

  private poll(): void {
    if (this.disposed) return;
    const entries: ResizeObserverEntry[] = [];
    for (let i = 0; i < this.targets.length; i++) {
      const target = this.targets[i];
      const rect = target.getBoundingClientRect();
      const key = this.rectKey(rect);
      const previous = this.sizes.get(target);
      if (previous !== key) {
        this.sizes.set(target, key);
        entries.push({ target, contentRect: rect });
      }
    }
    if (entries.length > 0) this.callback(entries, this);
    this.schedule();
  }
}

export interface IntersectionObserverInit {
  root: BlitzElement | null;
  threshold: number;
}

export interface IntersectionObserverEntry {
  target: BlitzElement;
  isIntersecting: boolean;
  intersectionRatio: number;
  boundingClientRect: DOMRect;
}

export type IntersectionObserverCallback = (
  entries: IntersectionObserverEntry[],
  observer: IntersectionObserver,
) => void;

export class IntersectionObserver {
  private callback: IntersectionObserverCallback;
  private root: BlitzElement | null;
  private threshold: number;
  private targets: BlitzElement[];
  private states: Map<BlitzElement, boolean>;
  private rafId: number;
  private disposed: boolean;

  constructor(callback: IntersectionObserverCallback, options: IntersectionObserverInit = {
    root: null,
    threshold: 0,
  }) {
    this.callback = callback;
    this.root = options.root;
    this.threshold = options.threshold;
    this.targets = [];
    this.states = new Map<BlitzElement, boolean>();
    this.rafId = 0;
    this.disposed = false;
  }

  observe(target: BlitzElement): void {
    for (let i = 0; i < this.targets.length; i++) {
      if (this.targets[i] === target) return;
    }
    this.targets.push(target);
    this.states.set(target, false);
    this.schedule();
  }

  unobserve(target: BlitzElement): void {
    const kept: BlitzElement[] = [];
    for (let i = 0; i < this.targets.length; i++) {
      if (this.targets[i] !== target) kept.push(this.targets[i]);
    }
    this.targets = kept;
    this.states.delete(target);
  }

  disconnect(): void {
    this.disposed = true;
    if (this.rafId !== 0) cancelAnimationFrame(this.rafId);
    this.rafId = 0;
    this.targets = [];
    this.states.clear();
  }

  private viewportRect(): DOMRect {
    if (this.root !== null) return this.root.getBoundingClientRect();
    return new DOMRect(0, 0, window.innerWidth, window.innerHeight);
  }

  private ratio(targetRect: DOMRect, rootRect: DOMRect): number {
    const area = targetRect.width * targetRect.height;
    if (area <= 0) return 0;
    const left = targetRect.left > rootRect.left ? targetRect.left : rootRect.left;
    const top = targetRect.top > rootRect.top ? targetRect.top : rootRect.top;
    const right = targetRect.right < rootRect.right ? targetRect.right : rootRect.right;
    const bottom = targetRect.bottom < rootRect.bottom ? targetRect.bottom : rootRect.bottom;
    const w = right - left;
    const h = bottom - top;
    if (w <= 0 || h <= 0) return 0;
    const overlap = w * h;
    return overlap > area ? 1 : overlap / area;
  }

  private schedule(): void {
    if (this.disposed || this.rafId !== 0 || this.targets.length === 0) return;
    const self = this;
    this.rafId = requestAnimationFrame(() => {
      self.rafId = 0;
      self.poll();
    });
  }

  private poll(): void {
    if (this.disposed) return;
    const rootRect = this.viewportRect();
    const entries: IntersectionObserverEntry[] = [];
    for (let i = 0; i < this.targets.length; i++) {
      const target = this.targets[i];
      const rect = target.getBoundingClientRect();
      const ratio = this.ratio(rect, rootRect);
      const intersecting = ratio >= this.threshold;
      const previous = this.states.get(target);
      if (previous !== intersecting) {
        this.states.set(target, intersecting);
        entries.push({
          target,
          isIntersecting: intersecting,
          intersectionRatio: ratio,
          boundingClientRect: rect,
        });
      }
    }
    if (entries.length > 0) this.callback(entries, this);
    this.schedule();
  }
}

export interface MutationRecord {
  type: string;
  target: BlitzNode;
  attributeName: string;
}

export type MutationCallback = (records: MutationRecord[], observer: MutationObserver) => void;

export interface MutationObserverInit {
  childList?: boolean;
  attributes?: boolean;
  characterData?: boolean;
  subtree?: boolean;
  attributeFilter?: string[];
}

interface MutationSubscription {
  target: BlitzNode;
  childList: boolean;
  attributes: boolean;
  characterData: boolean;
  subtree: boolean;
  attributeFilter: string[] | null;
}

export class MutationObserver {
  private callback: MutationCallback;
  private records: MutationRecord[];
  private subscriptions: MutationSubscription[];
  private rafId: number;
  private disposed: boolean;
  private hookId: number;

  constructor(callback: MutationCallback) {
    this.callback = callback;
    this.records = [];
    this.subscriptions = [];
    this.rafId = 0;
    this.disposed = false;
    this.hookId = addMutationHook(this.onRawMutation);
  }

  observe(target: BlitzNode, options: MutationObserverInit | null = null): void {
    if (this.disposed) return;
    for (let i = 0; i < this.subscriptions.length; i++) {
      const sub = this.subscriptions[i];
      if (sub.target.handle === target.handle && sub.target.doc === target.doc) {
        this.subscriptions.splice(i, 1);
        break;
      }
    }
    const childList = options === null || options.childList === undefined ? true : options.childList;
    const attributes = options === null || options.attributes === undefined ? true : options.attributes;
    const characterData = options === null || options.characterData === undefined ? true : options.characterData;
    const subtree = options === null || options.subtree === undefined ? false : options.subtree;
    const attributeFilter = options === null || options.attributeFilter === undefined
      ? null : options.attributeFilter;
    this.subscriptions.push({
      target,
      childList,
      attributes,
      characterData,
      subtree,
      attributeFilter,
    });
  }

  takeRecords(): MutationRecord[] {
    const batch = this.records;
    this.records = [];
    if (this.rafId !== 0) {
      cancelAnimationFrame(this.rafId);
      this.rafId = 0;
    }
    return batch;
  }

  private accepts(raw: RawMutationRecord, sub: MutationSubscription): boolean {
    if (raw.target.doc !== sub.target.doc) return false;
    const same = raw.target.handle === sub.target.handle;
    if (!same && !(sub.subtree && hasAncestor(raw.target.handle, sub.target.handle))) return false;
    if (raw.type === MUTATION_CHILD_LIST) return sub.childList;
    if (raw.type === MUTATION_ATTRIBUTES) {
      if (!sub.attributes) return false;
      if (sub.attributeFilter === null) return true;
      return sub.attributeFilter.indexOf(raw.attributeName) >= 0;
    }
    if (raw.type === MUTATION_CHARACTER_DATA) return sub.characterData;
    return false;
  }

  private onRawMutation: (raw: RawMutationRecord) => void = (raw: RawMutationRecord) => {
    if (this.disposed || this.subscriptions.length === 0) return;
    let matched = false;
    for (let i = 0; i < this.subscriptions.length; i++) {
      if (this.accepts(raw, this.subscriptions[i])) {
        matched = true;
        break;
      }
    }
    if (!matched) return;
    const target = wrapNode(raw.target.handle, raw.target.doc);
    if (target === null) return;
    this.records.push({ type: raw.type, target, attributeName: raw.attributeName });
    if (this.rafId === 0) {
      const self = this;
      this.rafId = requestAnimationFrame(() => {
        self.rafId = 0;
        const batch = self.records;
        self.records = [];
        if (batch.length > 0) self.callback(batch, self);
      });
    }
  };

  disconnect(): void {
    this.disposed = true;
    removeMutationHook(this.hookId);
    if (this.rafId !== 0) cancelAnimationFrame(this.rafId);
    this.rafId = 0;
    this.records = [];
    this.subscriptions = [];
  }
}

export interface MediaQueryList {
  readonly media: string;
  readonly matches: boolean;
  addEventListener(type: string, listener: (event: BlitzEvent) => void): void;
  removeEventListener(type: string, listener: (event: BlitzEvent) => void): void;
}

function parseMediaQuery(media: string): [boolean, number] {
  // Supports "(min-width: Npx)", "(max-width: Npx)", "(orientation: landscape|portrait)".
  if (media.indexOf("min-width") >= 0) {
    const start = media.indexOf(":");
    const end = media.indexOf("px", start);
    if (start >= 0 && end > start) {
      const value = parseInt(media.slice(start + 1, end), 10);
      return [true, value];
    }
  }
  if (media.indexOf("max-width") >= 0) {
    const start = media.indexOf(":");
    const end = media.indexOf("px", start);
    if (start >= 0 && end > start) {
      const value = parseInt(media.slice(start + 1, end), 10);
      return [false, value];
    }
  }
  return [true, 0];
}

export class BlitzMediaQueryList implements MediaQueryList {
  media: string;
  matches: boolean;
  private listeners: ((event: BlitzEvent) => void)[];
  private greater: boolean;
  private threshold: number;
  private rafId: number;

  constructor(media: string) {
    this.media = media;
    this.listeners = [];
    const [greater, threshold] = parseMediaQuery(media);
    this.greater = greater;
    this.threshold = threshold;
    this.matches = this.evaluate();
    this.rafId = 0;
    if (media.indexOf("orientation: landscape") >= 0) {
      this.greater = window.innerWidth >= window.innerHeight;
    } else if (media.indexOf("orientation: portrait") >= 0) {
      this.greater = window.innerWidth < window.innerHeight;
    }
    this.schedule();
  }

  private evaluate(): boolean {
    if (this.media.indexOf("orientation: landscape") >= 0) {
      return window.innerWidth >= window.innerHeight;
    }
    if (this.media.indexOf("orientation: portrait") >= 0) {
      return window.innerWidth < window.innerHeight;
    }
    return this.greater
      ? window.innerWidth >= this.threshold
      : window.innerWidth <= this.threshold;
  }

  private schedule(): void {
    const self = this;
    this.rafId = requestAnimationFrame(() => {
      self.rafId = 0;
      const next = self.evaluate();
      if (next !== self.matches) {
        self.matches = next;
        const ev = new BlitzEvent("change", null, null, 0, 0, 0, 0);
        const snapshot = self.listeners.slice();
        for (let i = 0; i < snapshot.length; i++) snapshot[i](ev);
      }
      self.schedule();
    });
  }

  addEventListener(type: string, listener: (event: BlitzEvent) => void): void {
    if (type !== "change") return;
    this.listeners.push(listener);
  }

  removeEventListener(type: string, listener: (event: BlitzEvent) => void): void {
    if (type !== "change") return;
    const kept: ((event: BlitzEvent) => void)[] = [];
    for (let i = 0; i < this.listeners.length; i++) {
      if (this.listeners[i] !== listener) kept.push(this.listeners[i]);
    }
    this.listeners = kept;
  }
}

export function matchMedia(media: string): MediaQueryList {
  return new BlitzMediaQueryList(media);
}
