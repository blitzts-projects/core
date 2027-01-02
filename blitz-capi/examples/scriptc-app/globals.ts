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

// scriptc requires each declared global to be initialized in the declaring
// module; these direct assignments establish the initial bindings, and
// `init()` refreshes them via `installGlobals()` on every document reset.
Object.assign(globalThis, {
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
