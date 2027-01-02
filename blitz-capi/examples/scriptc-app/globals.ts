/// <reference path="./blitz.d.ts" />
//! Entry-side Web global installation for scriptc.
//!
//! `ffi.json` only exports C functions; it cannot inject object globals such
//! as `window.document` or `window.localStorage`. Import this module as the
//! first statement of the native entry to expose standard Web globals on
//! `globalThis` for every module, including unmodified third-party TS sources.
//! No code changes are required in consumers.
import * as dom from "./dom.ts";
import * as historyMod from "./history.ts";
import * as eventsMod from "./events.ts";
import * as canvasMod from "./canvas2d.ts";

// Install the runtime Web globals without changing the TypeScript type world.
// scriptc derives global declarations from direct `Object.assign(globalThis, ...)`
// targets; passing the host as a plain record keeps every runtime binding while
// letting the standard `lib.dom.d.ts` supply the types (so `HTMLElement`,
// `document`, `window` and the event constructors stay single, consistent types).
// `installGlobals()` refreshes these bindings on every document reset.
const runtimeGlobals = globalThis as unknown as Record<string, unknown>;
Object.assign(runtimeGlobals, {
  reportError: undefined,
  customElements: dom.customElements,
  HTMLElement: dom.BlitzElement,
  ShadowRoot: dom.ShadowRoot,
  window: dom.window,
  document: dom.document,
  location: dom.window.location,
  history: dom.window.history,
  CSS: dom.CSS,
  DOMParser: dom.DOMParser,
  DOMRect: dom.DOMRect,
  Image: dom.Image,
  IntersectionObserver: dom.IntersectionObserver,
  MouseEvent: dom.MouseEvent,
  MutationObserver: dom.MutationObserver,
  NodeFilter: dom.NodeFilter,
  Range: dom.Range,
  ResizeObserver: dom.ResizeObserver,
  Selection: dom.Selection,
  WheelEvent: dom.WheelEvent,
  KeyboardEvent: dom.KeyboardEvent,
  FocusEvent: dom.FocusEvent,
  PointerEvent: dom.PointerEvent,
  ClipboardEvent: dom.ClipboardEvent,
  StorageEvent: dom.StorageEvent,
  ErrorEvent: dom.ErrorEvent,
  CompositionEvent: dom.CompositionEvent,
  DragEvent: dom.DragEvent,
  InputEvent: dom.InputEvent,
  UIEvent: dom.UIEvent,
  FileReader: dom.FileReader,
  FileList: dom.FileList,
  DOMStringMap: dom.DOMStringMap,
  XMLSerializer: dom.XMLSerializer,
  NodeIterator: dom.NodeIterator,
  TreeWalker: dom.TreeWalker,
  cancelAnimationFrame: dom.cancelAnimationFrame,
  getComputedStyle: dom.getComputedStyle,
  matchMedia: dom.matchMedia,
  requestAnimationFrame: dom.requestAnimationFrame,
});

dom.installGlobals();

export { installGlobals } from "./dom.ts";
