/// <reference path="./blitz.d.ts" />
//! Entry-side Web global installation for scriptc.
//!
//! `ffi.json` only exports C functions; it cannot inject object globals such
//! as `window.document` or `window.localStorage`. Import this module as the
//! first statement of the native entry to expose standard Web globals on
//! `globalThis` for every module, including unmodified third-party TS sources.
//! No code changes are required in consumers.
import "./blitz-abi.ts";
import * as dom from "./dom.ts";
import * as historyMod from "./history.ts";

declare global {
  type DOMHighResTimeStamp = number;
  interface PerformanceMeasureOptions {
    detail?: unknown;
    duration?: number;
    end?: string | number;
    start?: string | number;
  }
  var reportError: ((error: unknown) => void) | undefined;
  var customElements: dom.CustomElementRegistry;
  var HTMLElement: typeof dom.BlitzElement;
  type ShadowRoot = dom.ShadowRoot;
  var ShadowRoot: typeof dom.ShadowRoot;
  var window: dom.BlitzWindow;
  var document: dom.BlitzDocument;
  var location: historyMod.BlitzLocation;
  var history: historyMod.BlitzHistory;
  var CSS: typeof dom.CSS;
  var DOMParser: typeof dom.DOMParser;
  var DOMRect: typeof dom.DOMRect;
  var Image: typeof dom.Image;
  var IntersectionObserver: typeof dom.IntersectionObserver;
  var MouseEvent: typeof dom.MouseEvent;
  var MutationObserver: typeof dom.MutationObserver;
  var NodeFilter: typeof dom.NodeFilter;
  var Range: typeof dom.Range;
  var ResizeObserver: typeof dom.ResizeObserver;
  var Selection: typeof dom.Selection;
  var WheelEvent: typeof dom.WheelEvent;
  var KeyboardEvent: typeof dom.KeyboardEvent;
  var FocusEvent: typeof dom.FocusEvent;
  var PointerEvent: typeof dom.PointerEvent;
  var ClipboardEvent: typeof dom.ClipboardEvent;
  var StorageEvent: typeof dom.StorageEvent;
  var ErrorEvent: typeof dom.ErrorEvent;
  var CompositionEvent: typeof dom.CompositionEvent;
  var DragEvent: typeof dom.DragEvent;
  var InputEvent: typeof dom.InputEvent;
  var UIEvent: typeof dom.UIEvent;
  var FileReader: typeof dom.FileReader;
  var FileList: typeof dom.FileList;
  var FormData: typeof dom.FormData;
  type FormData = dom.FormData;
  var DOMStringMap: typeof dom.DOMStringMap;
  var XMLSerializer: typeof dom.XMLSerializer;
  var NodeIterator: typeof dom.NodeIterator;
  var TreeWalker: typeof dom.TreeWalker;
  var cancelAnimationFrame: typeof dom.cancelAnimationFrame;
  var getComputedStyle: typeof dom.getComputedStyle;
  var matchMedia: typeof dom.matchMedia;
  var requestAnimationFrame: typeof dom.requestAnimationFrame;
}

// scriptc requires each declared global to be initialized in the declaring
// module; these direct assignments establish the initial bindings, and
// `init()` refreshes them via `installGlobals()` on every document reset.
globalThis.reportError = undefined;
globalThis.customElements = dom.customElements;
globalThis.HTMLElement = dom.BlitzElement;
globalThis.ShadowRoot = dom.ShadowRoot;
globalThis.window = dom.window;
globalThis.document = dom.document;
globalThis.location = dom.window.location;
globalThis.history = dom.window.history;
globalThis.CSS = dom.CSS;
globalThis.DOMParser = dom.DOMParser;
globalThis.DOMRect = dom.DOMRect;
globalThis.Image = dom.Image;
globalThis.IntersectionObserver = dom.IntersectionObserver;
globalThis.MouseEvent = dom.MouseEvent;
globalThis.MutationObserver = dom.MutationObserver;
globalThis.NodeFilter = dom.NodeFilter;
globalThis.Range = dom.Range;
globalThis.ResizeObserver = dom.ResizeObserver;
globalThis.Selection = dom.Selection;
globalThis.WheelEvent = dom.WheelEvent;
globalThis.KeyboardEvent = dom.KeyboardEvent;
globalThis.FocusEvent = dom.FocusEvent;
globalThis.PointerEvent = dom.PointerEvent;
globalThis.ClipboardEvent = dom.ClipboardEvent;
globalThis.StorageEvent = dom.StorageEvent;
globalThis.ErrorEvent = dom.ErrorEvent;
globalThis.CompositionEvent = dom.CompositionEvent;
globalThis.DragEvent = dom.DragEvent;
globalThis.InputEvent = dom.InputEvent;
globalThis.UIEvent = dom.UIEvent;
globalThis.FileReader = dom.FileReader;
globalThis.FileList = dom.FileList;
globalThis.FormData = dom.FormData;
globalThis.DOMStringMap = dom.DOMStringMap;
globalThis.XMLSerializer = dom.XMLSerializer;
globalThis.NodeIterator = dom.NodeIterator;
globalThis.TreeWalker = dom.TreeWalker;
globalThis.cancelAnimationFrame = dom.cancelAnimationFrame;
globalThis.getComputedStyle = dom.getComputedStyle;
globalThis.matchMedia = dom.matchMedia;
globalThis.requestAnimationFrame = dom.requestAnimationFrame;

dom.installGlobals();

export { installGlobals } from "./dom.ts";
