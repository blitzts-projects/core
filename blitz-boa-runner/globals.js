// Web global shims for the Boa backend (`blitz-boa-runner`).
//
// Counterpart to `@blitzts/dom/globals` on the scriptc backend: installed once
// before any document script runs, so standard browser bundles (React/Vue/IDE
// apps) can use Web APIs that blitz-vibey-script has not bound natively yet.
// Native Boa bindings always take precedence over these fallbacks.
(function () {
  function memoryStorage() {
    const map = new Map();
    return {
      get length() { return map.size; },
      key(i) { return [...map.keys()][i] ?? null; },
      getItem(k) { const key = String(k); return map.has(key) ? map.get(key) : null; },
      setItem(k, v) { map.set(String(k), String(v)); },
      removeItem(k) { map.delete(String(k)); },
      clear() { map.clear(); },
    };
  }
  // blitz-vibey-script's module loader does not implement `init_import_meta`, so
  // `import.meta.url` is undefined inside ES modules. Vite's preload helper calls
  // `new URL(spec, import.meta.url)` and fails with "relative URL without a base".
  // Fall back to document.baseURI when a relative URL has no explicit base.
  if (typeof globalThis.URL === "function") {
    const NativeURL = globalThis.URL;
    function PatchedURL(input, base) {
      if (
        base === undefined &&
        typeof input === "string" &&
        !/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(input) &&
        typeof document !== "undefined" &&
        (document.baseURI || (typeof location !== "undefined" && location.href))
      ) {
        return new NativeURL(input, document.baseURI || location.href);
      }
      return base === undefined ? new NativeURL(input) : new NativeURL(input, base);
    }
    PatchedURL.prototype = NativeURL.prototype;
    PatchedURL.createObjectURL = NativeURL.createObjectURL;
    PatchedURL.revokeObjectURL = NativeURL.revokeObjectURL;
    globalThis.URL = PatchedURL;
  }
  if (typeof globalThis.localStorage === "undefined") globalThis.localStorage = memoryStorage();
  if (typeof globalThis.sessionStorage === "undefined") globalThis.sessionStorage = memoryStorage();
  if (typeof globalThis.matchMedia === "undefined") {
    globalThis.matchMedia = function matchMedia(query) {
      return {
        matches: false, media: String(query), onchange: null,
        addListener() {}, removeListener() {},
        addEventListener() {}, removeEventListener() {}, dispatchEvent() { return false; },
      };
    };
  }
  if (typeof globalThis.ResizeObserver === "undefined") {
    globalThis.ResizeObserver = class ResizeObserver {
      observe() {} unobserve() {} disconnect() {}
    };
  }
  if (typeof globalThis.MutationObserver === "undefined") {
    globalThis.MutationObserver = class MutationObserver {
      constructor(cb) { this._cb = cb; }
      observe() {} disconnect() {} takeRecords() { return []; }
    };
  }
  if (typeof globalThis.IntersectionObserver === "undefined") {
    globalThis.IntersectionObserver = class IntersectionObserver {
      constructor(cb) { this._cb = cb; }
      observe() {} unobserve() {} disconnect() {} takeRecords() { return []; }
    };
  }
  // Boa 0.22 exposes `Event` as an illegal constructor; Vite/React create
  // `new Event("vite:preloadError", ...)` and `new CustomEvent(...)` at runtime.
  try { new Event("probe"); } catch (_) {
    globalThis.Event = class Event {
      constructor(type, init = {}) {
        this.type = String(type);
        this.bubbles = Boolean(init.bubbles);
        this.cancelable = Boolean(init.cancelable);
        this.composed = Boolean(init.composed);
        this.detail = init.detail;
        this.defaultPrevented = false;
        this.target = null;
        this.currentTarget = null;
      }
      preventDefault() { this.defaultPrevented = true; }
      stopPropagation() {}
      stopImmediatePropagation() {}
      composedPath() { return []; }
    };
  }
  if (typeof globalThis.CustomEvent === "undefined" || (() => {
    try { new CustomEvent("probe"); return false; } catch (_) { return true; }
  })()) {
    globalThis.CustomEvent = class CustomEvent extends Event {
      constructor(type, init = {}) { super(type, init); this.detail = init.detail; }
    };
  }
  // Vite's preload helper reports failures via `window.dispatchEvent(new Event("vite:preloadError"))`;
  // blitz-vibey-script exposes `addEventListener` on `window` but no JS-side `dispatchEvent`.
  if (typeof window !== "undefined" && typeof window.dispatchEvent !== "function") {
    const listeners = new Map();
    const origAdd = typeof window.addEventListener === "function" ? window.addEventListener.bind(window) : null;
    const origRemove = typeof window.removeEventListener === "function" ? window.removeEventListener.bind(window) : null;
    window.addEventListener = function (type, listener, options) {
      if (!listeners.has(type)) listeners.set(type, new Set());
      listeners.get(type).add(listener);
      return origAdd ? origAdd(type, listener, options) : undefined;
    };
    window.removeEventListener = function (type, listener, options) {
      listeners.get(type)?.delete(listener);
      return origRemove ? origRemove(type, listener, options) : undefined;
    };
    window.dispatchEvent = function (event) {
      if (event && event.target === null) event.target = window;
      for (const listener of [...(listeners.get(event?.type) || [])]) {
        if (typeof listener !== "function") continue;
        try { listener.call(window, event); }
        catch (e) { if (typeof __blitz_send_message === "function") __blitz_send_message("listener error: " + String(e)); }
      }
      return !(event && event.cancelable && event.defaultPrevented);
    };
  }
  // The Boa fork's bundled ICU blob lacks dictionary segmenter data
  // (SegmenterDictionaryAutoV2), so `new Intl.Segmenter(...)` fails at
  // construction. Editors (CodeMirror) use it for word boundaries; provide a
  // pure-JS approximation when the native one is unusable.
  try { new Intl.Segmenter("en", { granularity: "word" }).segment("a b"); }
  catch (_) {
    const WORD_RE = /[\p{L}\p{N}\p{M}_]+|[^\p{L}\p{N}\p{M}_\s]+|\s+/gsu;
    const SENT_RE = /[^.!?]*[.!?]+["')\]]*\s*|[^.!?]+$/gsu;
    class JsSegmenter {
      constructor(locale, options = {}) {
        this.locale = String(locale || "en");
        this.granularity = options.granularity || "grapheme";
      }
      segment(input) {
        const text = String(input);
        const segments = [];
        if (this.granularity === "word") {
          for (const m of text.matchAll(WORD_RE)) {
            segments.push({ segment: m[0], index: m.index, isWordLike: /[\p{L}\p{N}\p{M}_]/u.test(m[0][0]) });
          }
        } else if (this.granularity === "sentence") {
          for (const m of text.matchAll(SENT_RE)) {
            segments.push({ segment: m[0], index: m.index });
          }
        } else {
          let i = 0;
          for (const ch of Array.from(text)) {
            segments.push({ segment: ch, index: i });
            i += ch.length;
          }
        }
        return {
          [Symbol.iterator]() { return segments[Symbol.iterator](); },
          containing(index) {
            let found = segments[0];
            for (const s of segments) {
              if (s.index <= index) found = s;
              else break;
            }
            return found;
          },
        };
      }
      resolvedOptions() { return { locale: this.locale, granularity: this.granularity }; }
    }
    globalThis.Intl.Segmenter = JsSegmenter;
  }
  // React's scheduler and app code create MessageChannels to dispatch tasks
  // and acknowledge snapshots (`port1.postMessage` -> peer `onmessage`).
  // Boa / blitz-vibey-script provide neither; implement a minimal in-process pair.
  if (typeof globalThis.MessageChannel === "undefined") {
    const schedule = (fn) => {
      if (typeof queueMicrotask === "function") queueMicrotask(fn);
      else setTimeout(fn, 0);
    };
    const invokeListener = (listener, port, event) => {
      try {
        if (typeof listener === "function") listener.call(port, event);
        else if (listener && typeof listener.handleEvent === "function") listener.handleEvent(event);
      } catch (e) {
        if (typeof __blitz_send_message === "function") __blitz_send_message("message listener error: " + String(e));
      }
    };
    class MessagePort {
      constructor() {
        this._peer = null;
        this._listeners = new Set();
        this.onmessage = null;
        this.onmessageerror = null;
        this._closed = false;
      }
      postMessage(message) {
        if (this._closed || !this._peer) return;
        let data = message;
        try {
          if (typeof structuredClone === "function") data = structuredClone(message);
        } catch (_) {}
        const target = this._peer;
        schedule(() => {
          if (target._closed) return;
          const event = {
            type: "message",
            data,
            target,
            currentTarget: target,
            ports: [],
            preventDefault() {},
            stopPropagation() {},
            stopImmediatePropagation() {},
          };
          if (typeof target.onmessage === "function") invokeListener(target.onmessage, target, event);
          for (const listener of [...target._listeners]) invokeListener(listener, target, event);
        });
      }
      addEventListener(type, listener) {
        if (String(type) !== "message" || !listener) return;
        this._listeners.add(listener);
      }
      removeEventListener(type, listener) {
        if (String(type) !== "message") return;
        this._listeners.delete(listener);
      }
      start() {}
      close() {
        this._closed = true;
        this._listeners.clear();
        this.onmessage = null;
      }
    }
    globalThis.MessagePort = MessagePort;
    globalThis.MessageChannel = class MessageChannel {
      constructor() {
        this.port1 = new MessagePort();
        this.port2 = new MessagePort();
        this.port1._peer = this.port2;
        this.port2._peer = this.port1;
      }
    };
  }
  // Boa runtime does not provide the Web Performance API.
  if (typeof globalThis.performance === "undefined" || typeof globalThis.performance?.now !== "function") {
    const timeOrigin = Date.now();
    globalThis.performance = {
      timeOrigin,
      now() { return Date.now() - timeOrigin; },
      mark() {}, measure() {}, clearMarks() {}, clearMeasures() {},
      getEntries() { return []; }, getEntriesByName() { return []; }, getEntriesByType() { return []; },
      toJSON() { return { timeOrigin }; },
    };
  }
  if (typeof Element !== "undefined" && typeof Element.prototype.append === "undefined" && typeof Element.prototype.appendChild === "function") {
    Element.prototype.append = function append(...nodes) {
      for (const n of nodes) this.appendChild(n);
    };
  }
  if (typeof Element !== "undefined" && typeof Element.prototype.addEventListener === "function") {
    // blitz-vibey-script has no JS-side `dispatchEvent` and does not fire `load`
    // for dynamically inserted <link> elements. Vite's preload helper awaits
    // that event for CSS chunks, which would leave top-level await pending
    // forever. Resolve LINK load listeners on the microtask queue instead.
    const originalAddEventListener = Element.prototype.addEventListener;
    Element.prototype.addEventListener = function addEventListener(type, listener, options) {
      const result = originalAddEventListener.call(this, type, listener, options);
      if (this.tagName === "LINK" && type === "load" && typeof listener === "function") {
        Promise.resolve().then(() => {
          try { listener.call(this, { type: "load", target: this }); } catch (_) {}
        });
      }
      return result;
    };
  }
  if (typeof Element !== "undefined" && typeof Element.prototype.toggleAttribute !== "function") {
    Element.prototype.toggleAttribute = function toggleAttribute(name, force) {
      const has = this.hasAttribute(name);
      const want = force === undefined ? !has : Boolean(force);
      if (want && !has) this.setAttribute(name, "");
      else if (!want && has) this.removeAttribute(name);
      return want;
    };
  }
  if (typeof navigator !== "undefined" && navigator.language === undefined) {
    try { Object.defineProperty(navigator, "language", { value: "en-US", configurable: true }); }
    catch (_) { navigator.language = "en-US"; }
  }
  if (typeof document !== "undefined") {
    try {
      if (document.hidden === undefined) {
        Object.defineProperty(document, "hidden", { value: false, configurable: true });
      }
    } catch (_) {}
    try {
      if (document.baseURI === undefined) {
        Object.defineProperty(document, "baseURI", { get: () => location.href, configurable: true });
      }
      if (document.URL === undefined) {
        Object.defineProperty(document, "URL", { get: () => location.href, configurable: true });
      }
    } catch (_) {}
  }
  // ScriptDocument::poll only drains Boa's job queue when a timer fires.
  // Frameworks like React schedule rendering through microtasks, so keep a
  // 0ms timer armed to drive the job queue on every poll (bounded by the
  // runner's virtual-time budget and tick limit).
  if (typeof setTimeout === "function") {
    (function pumpMicrotasks() {
      setTimeout(pumpMicrotasks, 0);
    })();
  }
  if (typeof __blitz_send_message === "function") {
    window.addEventListener("unhandledrejection", function (e) {
      __blitz_send_message("unhandledrejection: " + String(e.reason));
    });
    window.addEventListener("error", function (e) {
      __blitz_send_message("window.error: " + String(e.message || e.error));
    });
  }
})();
