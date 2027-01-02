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
import * as eventsMod from "./events.ts";
import * as canvasMod from "./canvas2d.ts";

declare global {
  type DOMParser = dom.DOMParser;
  type DOMRect = dom.DOMRect;
  type Image = dom.Image;
  type IntersectionObserver = dom.IntersectionObserver;
  type MouseEvent = dom.MouseEvent;
  type MutationObserver = dom.MutationObserver;
  type NodeFilter = dom.NodeFilter;
  type Range = dom.Range;
  type ResizeObserver = dom.ResizeObserver;
  type Selection = dom.Selection;
  type WheelEvent = dom.WheelEvent;
  type KeyboardEvent = dom.KeyboardEvent;
  type FocusEvent = dom.FocusEvent;
  type PointerEvent = dom.PointerEvent;
  type ClipboardEvent = dom.ClipboardEvent;
  type StorageEvent = dom.StorageEvent;
  type ErrorEvent = dom.ErrorEvent;
  type CompositionEvent = dom.CompositionEvent;
  type DragEvent = dom.DragEvent;
  type InputEvent = dom.InputEvent;
  type FileReader = dom.FileReader;
  type FileList = dom.FileList;
  type DOMStringMap = dom.DOMStringMap;
  type XMLSerializer = dom.XMLSerializer;
  type NodeIterator = dom.NodeIterator;
  type TreeWalker = dom.TreeWalker;
  // Standard DOM type names used by unmodified third-party TypeScript sources.
  // All element subtypes are projected onto the single Blitz node type because
  // Blitz has one C ABI element handle; this keeps preflight type-only code valid
  // without introducing a second DOM tree or runtime casts.
  type EventInit = eventsMod.EventInit;
  type CustomEventInit = eventsMod.CustomEventInit;
  type UIEventInit = eventsMod.UIEventInit;
  type MouseEventInit = eventsMod.MouseEventInit;
  type KeyboardEventInit = eventsMod.KeyboardEventInit;
  type WheelEventInit = eventsMod.WheelEventInit;
  type PointerEventInit = eventsMod.PointerEventInit;
  type InputEventInit = eventsMod.InputEventInit;
  type FocusEventInit = eventsMod.FocusEventInit;
  type ClipboardEventInit = eventsMod.ClipboardEventInit;
  type StorageEventInit = eventsMod.StorageEventInit;
  // `EventListener`, `MessageEventInit`, `ErrorEventInit`, `Storage` and
  // `FormData` are already declared by Node's `web-globals` types when a
  // project installs `@types/node >= 22.20`; redeclaring them here causes
  // SC0001 duplicate identifier errors.
  type CompositionEventInit = eventsMod.CompositionEventInit;
  type DragEventInit = eventsMod.DragEventInit;
  type UIEvent = dom.UIEvent;
  type CSSStyleDeclaration = dom.CSSStyleDeclaration;
  type CanvasRenderingContext2D = canvasMod.CanvasRenderingContext2D;
  type Path2D = canvasMod.Path2D;
  type ImageData = canvasMod.ImageData;
  type DOMMatrix = canvasMod.DOMMatrix;
  type DOMMatrixReadOnly = canvasMod.DOMMatrix;
  type TextMetrics = canvasMod.TextMetrics;
  type Node = dom.BlitzNode;
  type Element = dom.BlitzElement;
  type HTMLElement = dom.BlitzElement;
  type Document = dom.BlitzDocument;
  type Window = dom.BlitzWindow;
  type DocumentFragment = dom.BlitzDocumentFragment;
  type Text = dom.BlitzText;
  type Comment = dom.BlitzComment;
  type ParentNode = dom.BlitzNode;
  type ChildNode = dom.BlitzNode;
  type AbstractRange = dom.Range;
  type HTMLAnchorElement = dom.BlitzElement;
  type HTMLButtonElement = dom.BlitzElement;
  type HTMLCanvasElement = dom.BlitzElement;
  type HTMLDetailsElement = dom.BlitzElement;
  type HTMLDivElement = dom.BlitzElement;
  type HTMLFormElement = dom.BlitzElement;
  type HTMLIFrameElement = dom.BlitzElement;
  type HTMLImageElement = dom.BlitzElement;
  type HTMLInputElement = dom.BlitzElement;
  type HTMLLIElement = dom.BlitzElement;
  type HTMLLinkElement = dom.BlitzElement;
  type HTMLOListElement = dom.BlitzElement;
  type HTMLParagraphElement = dom.BlitzElement;
  type HTMLPreElement = dom.BlitzElement;
  type HTMLScriptElement = dom.BlitzElement;
  type HTMLSpanElement = dom.BlitzElement;
  type HTMLTableElement = dom.BlitzElement;
  type HTMLTableRowElement = dom.BlitzElement;
  type HTMLTextAreaElement = dom.BlitzElement;
  type HTMLUListElement = dom.BlitzElement;
  type SVGElement = dom.BlitzElement;
  type SVGSVGElement = dom.BlitzElement;
  type SVGFEColorMatrixElement = dom.BlitzElement;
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
