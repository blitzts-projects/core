/// <reference path="./blitz.d.ts" />
//! Regression for Light DOM Custom Elements v1 on top of Blitz's C ABI.

import "./globals.ts";
import { init, installGlobals } from "./dom.ts";

function fail(message: string): never {
  throw new Error(message);
}
function assert(cond: boolean, message: string): void {
  if (!cond) fail(message);
}

const events: string[] = [];

class MyCounter extends HTMLElement {
  static observedAttributes: string[] = ["count"];
  count: number = 0;
  connectedCallback(): void {
    events.push("connected:" + this.getAttribute("count"));
  }
  disconnectedCallback(): void {
    events.push("disconnected:" + this.getAttribute("count"));
  }
  attributeChangedCallback(name: string, oldValue: string | null, newValue: string | null): void {
    events.push("attr:" + name + ":" + oldValue + "->" + newValue);
    if (name === "count") {
      this.count = parseInt(newValue ?? "0", 10);
      this.textContent = "COUNT=" + this.count.toString();
    }
  }
}

class MyLate extends HTMLElement {
  connectedCallback(): void {
    events.push("late-connected:" + this.getAttribute("label"));
  }
}

customElements.define("my-counter", MyCounter);
assert(customElements.get("my-counter") === MyCounter, "customElements.get");

let threw = false;
try {
  customElements.define("my-counter", MyCounter);
} catch (_e) {
  threw = true;
}
assert(threw, "duplicate define must throw");

threw = false;
try {
  customElements.define("invalid", MyCounter);
} catch (_e) {
  threw = true;
}
assert(threw, "name without hyphen must throw");

const doc = init({
  html: "<html><head><title>Custom Elements</title></head><body>"
    + "<div id='root'><my-counter count='3'></my-counter></div>"
    + "<my-late label='late'></my-late>"
    + "</body></html>",
  css: "my-counter { display: block; background: #2563eb; color: white; padding: 8px; }",
});
installGlobals();

const first = document.querySelector("my-counter");
if (first === null) fail("querySelector found my-counter");
assert(first instanceof MyCounter, "parsed element upgraded to MyCounter");
assert((first as MyCounter).count === 3, "observed attribute applied on upgrade");
assert(first.textContent === "COUNT=3", "upgrade rendered text");
assert(events.indexOf("attr:count:null->3") >= 0, "upgrade fires attributeChangedCallback");
assert(events.indexOf("connected:3") > events.indexOf("attr:count:null->3"), "attributeChanged before connected");

first.setAttribute("count", "9");
assert((first as MyCounter).count === 9, "setAttribute updates custom element");
assert(first.textContent === "COUNT=9", "attributeChangedCallback rendered");
assert(events.indexOf("attr:count:3->9") >= 0, "setAttribute fires attributeChangedCallback");

first.removeAttribute("count");
assert(events.indexOf("attr:count:9->null") >= 0, "removeAttribute fires attributeChangedCallback");

const root = document.getElementById("root")!;
const created = document.createElement("my-counter") as MyCounter;
assert(created instanceof MyCounter, "createElement returns custom instance");
const beforeAppend = events.length;
root.appendChild(created);
assert(events.length > beforeAppend && events[events.length - 1] === "connected:null", "appendChild fires connectedCallback");
created.setAttribute("count", "12");
assert(created.count === 12, "dynamically created element observes attributes");
const cloned = created.cloneNode(false);
assert(cloned instanceof MyCounter, "cloneNode produces custom instance");
assert(events[events.length - 1] === "attr:count:null->12", "cloneNode does not fire connectedCallback");

const beforeRemove = events.length;
created.remove();
assert(events.length > beforeRemove && events[events.length - 1] === "disconnected:12", "remove fires disconnectedCallback");

root.innerHTML = "<my-counter count='5'></my-counter>";
const fromHtml = root.querySelector("my-counter") as MyCounter;
assert(fromHtml instanceof MyCounter && fromHtml.count === 5, "innerHTML upgrades custom elements");
assert(events.indexOf("connected:5") >= 0, "innerHTML fires connectedCallback");

// Render check: Blitz CSS selects the custom element tag as a normal element.
doc.resolve();
const rgba = new Uint8Array(800 * 600 * 4);
const rendered = blitzDocumentRender(doc.handle, rgba);
assert(rendered === rgba.length, "render succeeded");
let blue = 0;
for (let i = 0; i < rgba.length; i += 4) {
  if (rgba[i + 2] > 180 && rgba[i] < 80) blue++;
}
assert(blue > 100, "custom element CSS background rendered");

const beforeClear = events.length;
root.textContent = "";
assert(events.length > beforeClear && events[events.length - 1] === "disconnected:5", "textContent clear fires disconnectedCallback");

// Late definition upgrades an already-parsed document and resolves whenDefined.
customElements.whenDefined("my-late").then((ctor: typeof HTMLElement) => {
  assert(ctor === MyLate, "whenDefined resolves with constructor");
  console.log("Custom Elements verify passed (" + events.length + " lifecycle events, " + blue + " blue px)");
});
customElements.define("my-late", MyLate);
assert(customElements.get("my-late") === MyLate, "late define visible via get");
assert(document.querySelector("my-late") instanceof MyLate, "late define upgrades existing document");
assert(events.indexOf("late-connected:late") >= 0, "late define fires connectedCallback");
