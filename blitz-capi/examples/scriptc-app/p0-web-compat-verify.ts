/// <reference path="./blitz.d.ts" />
//! P0 Web compatibility regression: CSS/DOM selector parity, host globals,
//! window listener options (capture/once/signal) and `composedPath()`.

import "./globals.ts";
import { init, document, window, getComputedStyle, Event as DomEvent } from "./dom.ts";

function fail(message: string): never {
  throw new Error(message);
}
function assert(cond: boolean, message: string): void {
  if (!cond) fail(message);
}

const APP_HTML = `<!doctype html><html><head><title>compat</title></head><body>
<div id="root" class="box">
  <p id="p1" class="a first" data-role="intro" data-tags="alpha beta" data-code="en-US">one</p>
  <p id="p2" class="a" data-role="body" data-code="fr-FR">two</p>
  <span id="s1" class="a">three</span>
  <section id="sec"><p id="p3" class="a nested">four</p></section>
</div>
</body></html>`;
const APP_CSS = `body p.a { background-color: rgb(255, 0, 0); }`;

init({ html: APP_HTML, css: APP_CSS, width: 400, height: 300 });

// 1. Selector engine parity with CSS: combinators, groups, attribute operators, pseudo-classes.
assert(document.querySelector("body p.a")?.id === "p1", "descendant selector");
assert(document.querySelectorAll("body > div#root > p.a").length === 2, "child combinator");
assert(document.querySelectorAll("#root > p + p").length === 1, "adjacent sibling combinator");
assert(document.querySelectorAll("#root > p.a ~ span").length === 1, "general sibling combinator");
assert(document.querySelectorAll("p.a, span").length === 4, "comma-separated selector groups");
assert(document.querySelectorAll('[data-role="intro"]').length === 1, "attribute =");
assert(document.querySelectorAll('[data-tags~="beta"]').length === 1, "attribute ~=");
assert(document.querySelectorAll('[data-code|="en"]').length === 1, "attribute |=");
assert(document.querySelectorAll('[data-role^="bo"]').length === 1, "attribute ^=");
assert(document.querySelectorAll('[data-role$="ro"]').length === 1, "attribute $=");
assert(document.querySelectorAll('[data-role*="od"]').length === 1, "attribute *=");
assert(document.querySelectorAll("#root > p:first-child").length === 1, ":first-child");
assert(document.querySelectorAll("#root > :last-child").length === 1, ":last-child");
assert(document.querySelectorAll("#root > p:nth-child(2)").length === 1, ":nth-child");
assert(document.querySelectorAll("#root > p:not(.first)").length === 1, ":not()");
assert(document.querySelector("#root > p")?.closest("div#root")?.id === "root", "closest with combinators");
const nested = document.querySelector("#root > section > p");
assert(nested !== null && nested.matches("body p.a.nested"), "matches with combinators");
const cssHit = document.querySelector("body p.a");
assert(cssHit !== null && getComputedStyle(cssHit).backgroundColor.indexOf("255") >= 0,
  "CSS and DOM selector parity");
console.log("selectors: OK");

// 2. Host-provided Web globals must exist at runtime; DOM layer must not shadow them.
// `FormData` is a Node global that ScriptC native code cannot construct or
// access [SC2020], so it is never installed globally: the codemod rewrites
// bare `FormData` and `window.FormData` to an import from `@blitzts/dom`.
assert(typeof Event === "function" && typeof CustomEvent === "function", "Event / CustomEvent globals");
assert(typeof AbortController === "function" && typeof AbortSignal === "function", "AbortController / AbortSignal globals");
assert(typeof URLSearchParams === "function" && typeof fetch === "function", "URLSearchParams / fetch globals");
assert(new Event("compat:evt", { composed: true }).composed === true, "Event.composed init");
assert(globalThis.localStorage === window.localStorage, "localStorage global binding");
console.log("globals: OK");

// 3. window.addEventListener options: capture / once / signal.
const order: string[] = [];
window.addEventListener("compat:order", () => order.push("capture"), true);
window.addEventListener("compat:order", () => order.push("bubble"), false);
window.dispatchEvent(new DomEvent("compat:order"));
assert(order.join(",") === "capture,bubble", "window capture before bubble: " + order.join(","));

let onceCount = 0;
window.addEventListener("compat:once", () => { onceCount++; }, { once: true });
window.dispatchEvent(new DomEvent("compat:once"));
window.dispatchEvent(new DomEvent("compat:once"));
assert(onceCount === 1, "window once option");

const controller = new AbortController();
let signalCount = 0;
window.addEventListener("compat:signal", () => { signalCount++; }, { signal: controller.signal });
window.dispatchEvent(new DomEvent("compat:signal"));
controller.abort();
window.dispatchEvent(new DomEvent("compat:signal"));
assert(signalCount === 1, "window signal option");

function mustGet(id: string) {
  const found = document.getElementById(id);
  if (found === null) fail("missing element: " + id);
  return found;
}
const el = mustGet("root");
const p1 = mustGet("p1");
let elSignalCount = 0;
const elController = new AbortController();
el.addEventListener("click", () => { elSignalCount++; }, { signal: elController.signal });
document.synthesizeClick(p1);
elController.abort();
document.synthesizeClick(p1);
assert(elSignalCount === 1, "element signal option");

// 4. Engine-dispatched events expose composed and composedPath().
let pathLen = 0;
let composed = false;
let pathHead = false;
let pathDocument = false;
let pathWindow = false;
el.addEventListener("click", (ev) => {
  composed = ev.composed;
  const path = ev.composedPath();
  pathLen = path.length;
  pathHead = path.length > 0 && path[0] === p1;
  pathDocument = path.length >= 2 && path[path.length - 2] === document;
  pathWindow = path.length >= 1 && path[path.length - 1] === window;
});
document.synthesizeClick(p1);
assert(composed, "engine event composed flag");
assert(pathHead && pathLen >= 4, "composedPath target and ancestors: " + pathLen.toString());
assert(pathDocument && pathWindow, "composedPath ends with document/window");
console.log("window listeners / composedPath: OK");

console.log("P0 Web compatibility verify passed");
