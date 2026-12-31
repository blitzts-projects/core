/// <reference path="./blitz.d.ts" />
// End-to-end verification of P0 event model, focus and form input.

import { document, init, EVENT_PHASE_CAPTURING, EVENT_PHASE_AT_TARGET } from "./dom.ts";

init({
  html: `<!doctype html>
<html><body>
  <div id="outer"><div id="inner"><button id="btn">Go</button></div></div>
  <input id="field" value="">
  <input id="check" type="checkbox">
</body></html>`,
  width: 800,
  height: 600,
});

const log: string[] = [];
const outer = document.getElementById("outer");
const inner = document.getElementById("inner");
const btn = document.getElementById("btn");
const body = document.body;
if (outer === null || inner === null || btn === null || body === null) throw new Error("missing nodes");

let prevented = false;
outer.addEventListener("click", (e) => log.push("outer-capture:" + e.eventPhase), true);
outer.addEventListener("click", (e) => log.push("outer-bubble:" + e.eventPhase), false);
inner.addEventListener("click", (e) => log.push("inner-bubble:" + e.eventPhase), false);
btn.addEventListener("click", (e) => {
  log.push("btn-1:" + e.eventPhase + ":" + e.button);
});
btn.addEventListener("click", (e) => {
  log.push("btn-2");
  e.stopPropagation();
  e.preventDefault();
  prevented = e.defaultPrevented;
});
btn.addEventListener("click", () => log.push("btn-3"));
btn.click();
console.log("chain:", log.join(" | "));
console.log("prevented:", prevented);

// once + removeEventListener
let onceCount = 0;
let removedCount = 0;
const removed = (): void => { removedCount++; };
btn.addEventListener("click", () => { onceCount++; }, { once: true });
btn.addEventListener("click", removed);
btn.removeEventListener("click", removed);
btn.click();
btn.click();
console.log("once:", onceCount, "removed:", removedCount);

// stopImmediatePropagation
const log2: string[] = [];
const t2 = document.createElement("button");
body.appendChild(t2);
t2.addEventListener("click", (e) => {
  log2.push("A");
  e.stopImmediatePropagation();
});
t2.addEventListener("click", () => log2.push("B"));
t2.click();
console.log("immediate:", log2.join(","));

// capture ordering sanity
const log3: string[] = [];
const t3 = document.createElement("button");
body.appendChild(t3);
t3.addEventListener("click", () => log3.push("capture"), true);
t3.addEventListener("click", () => log3.push("bubble"), false);
t3.click();
console.log("target-phase:", log3.join(","), "capture-const:", EVENT_PHASE_CAPTURING, "target-const:", EVENT_PHASE_AT_TARGET);

// focus + form input
const field = document.getElementById("field");
const check = document.getElementById("check");
if (field === null || check === null) throw new Error("missing inputs");
document.resolve();
field.focus();
console.log("activeElement:", document.activeElement !== null ? document.activeElement.id : "none");
let inputEvents = 0;
field.addEventListener("input", () => { inputEvents++; });
document.dispatchTextInput("hello");
console.log("value:", field.value, "inputEvents:", inputEvents);
field.value = "world";
console.log("value after set:", field.value);
console.log("checked before:", check.checked);
check.checked = true;
console.log("checked after:", check.checked);
field.blur();
console.log("activeElement after blur:", document.activeElement !== null ? document.activeElement.id : "none");

// wheel dispatch (hover target falls back to the root element)
let wheelDelta = 0;
const rootEl = document.documentElement;
if (rootEl !== null) rootEl.addEventListener("wheel", (e) => { wheelDelta += e.deltaY; });
document.dispatchWheel(10, 10, 0, 24);
console.log("wheel deltaY:", wheelDelta);
console.log("p0-verify done");
