/// <reference path="./blitz.d.ts" />
//! Regression for ShadyCSS-style Shadow DOM style encapsulation.

import "./globals.ts";
import { BlitzElement, init, installGlobals } from "./dom.ts";
import { scopeGlobalStyles, scopeShadowStyles } from "./shadow-dom.ts";

function fail(message: string): never {
  throw new Error(message);
}
function assert(cond: boolean, message: string): void {
  if (!cond) fail(message);
}
function styleOf(el: BlitzElement, prop: string): string {
  return getComputedStyle(el).getPropertyValue(prop);
}

// --- Pure CSS rewriting checks ---
const globalRewritten = scopeGlobalStyles(
  "p.a { color: red; } @media (min-width: 1px) { .box:hover { color: blue; } } @keyframes spin { from { opacity: 0 } to { opacity: 1 } }",
);
assert(globalRewritten.indexOf("p.a:not([data-bz-scope])") >= 0, "global selector excluded");
assert(globalRewritten.indexOf(".box:not([data-bz-scope]):hover") >= 0, "global pseudo + @media rewritten");
assert(globalRewritten.indexOf("@keyframes spin { from { opacity: 0 } to { opacity: 1 } }") >= 0, "keyframes untouched");

const shadowRewritten = scopeShadowStyles(
  ":host { display: block; } :host(.active) p { color: blue; } ::slotted(.light) { color: green; } p:hover { color: red; }",
  "bz-my-card",
  "my-card",
);
assert(shadowRewritten.indexOf("my-card[data-bz-host=\"bz-my-card\"]") >= 0, ":host rewritten");
assert(shadowRewritten.indexOf("my-card[data-bz-host=\"bz-my-card\"].active p[data-bz-scope=\"bz-my-card\"]") >= 0, ":host(.active) rewritten");
assert(shadowRewritten.indexOf("my-card > .light:not([data-bz-scope])") >= 0, "::slotted rewritten");
assert(shadowRewritten.indexOf("p[data-bz-scope=\"bz-my-card\"]:hover") >= 0, "shadow pseudo rewritten");

// --- Custom elements with shadow stylesheets ---
class MyCard extends HTMLElement {
  connectedCallback(): void {
    const root: ShadowRoot = this.attachShadow({ mode: "open" });
    root.innerHTML = "<style>"
      + ":host { display: block; }"
      + ":host(.active) { color: rgb(1, 2, 3); }"
      + "p.a { color: rgb(0, 0, 255); }"
      + "p.a:hover { color: rgb(255, 255, 0); }"
      + ".only-card { color: rgb(4, 5, 6); }"
      + "@media (min-width: 1px) { .media-card { color: rgb(7, 8, 9); } }"
      + "</style>"
      + "<p class=\"a\">IN</p><span class=\"only-card\">CARD</span><span class=\"media-card\">MEDIA</span>";
  }
}
class MyBadge extends HTMLElement {
  connectedCallback(): void {
    this.attachShadow({ mode: "open" }).innerHTML = "<style>p.a { color: rgb(10, 11, 12); }</style><p class=\"a\">BADGE</p>";
  }
}
class MySlot extends HTMLElement {
  connectedCallback(): void {
    this.attachShadow({ mode: "open" }).innerHTML = "<style>slot::slotted(.light) { color: rgb(13, 14, 15); }</style>";
  }
}
class MyClosed extends HTMLElement {
  connectedCallback(): void {
    const root = this.attachShadow({ mode: "closed" });
    root.innerHTML = "<style>p { color: rgb(16, 17, 18); }</style><p>CLOSED</p>";
  }
}

customElements.define("my-card", MyCard);
customElements.define("my-badge", MyBadge);
customElements.define("my-slot", MySlot);
customElements.define("my-closed", MyClosed);

const globalCss = "p.a { color: rgb(255, 0, 0); background-color: rgb(255, 0, 0); }"
  + "@media (min-width: 1px) { .media-global { color: rgb(200, 0, 0); } }";
const doc = init({
  html: "<html><head><title>Shadow DOM</title></head><body>"
    + "<p class=\"a\">OUT</p>"
    + "<span class=\"media-global\">GLOBAL_MEDIA</span>"
    + "<my-card></my-card>"
    + "<my-card></my-card>"
    + "<my-badge></my-badge>"
    + "<my-slot><span class=\"light\">LIGHT</span></my-slot>"
    + "<my-closed></my-closed>"
    + "</body></html>",
  css: globalCss,
});
installGlobals();

const outer = document.querySelector("p")!;
assert(styleOf(outer, "color") === "rgb(255, 0, 0)", "global color outside");
assert(styleOf(outer, "background-color") === "rgb(255, 0, 0)", "global background outside");
const globalMedia = document.querySelector(".media-global")!;
assert(styleOf(globalMedia, "color") === "rgb(200, 0, 0)", "global @media applies outside");

const cards = document.querySelectorAll("my-card");
assert(cards.length === 2, "two my-card instances");
const card = cards[0];
assert(card instanceof MyCard, "upgraded to MyCard");
assert(card.shadowRoot !== null, "open shadowRoot visible");
assert(card.shadowRoot!.mode === "open", "mode is open");
assert(card.getAttribute("data-bz-host") === "bz-my-card", "host carries host attribute");
assert(card.getAttribute("data-bz-scope") === null, "host does not carry scope attribute");

const inner = card.firstElementChild!;
assert(inner.getAttribute("data-bz-scope") === "bz-my-card", "shadow child tagged with scope");
assert(styleOf(inner, "color") === "rgb(0, 0, 255)", "shadow CSS color inside");
assert(styleOf(inner, "background-color") === "rgba(0, 0, 0, 0)", "global background excluded inside");
assert(styleOf(card.querySelector(".only-card")!, "color") === "rgb(4, 5, 6)", "scoped class rule");
assert(styleOf(card.querySelector(".media-card")!, "color") === "rgb(7, 8, 9)", "scoped @media rule");
assert(styleOf(card.querySelector(".media-card")!, "color") !== styleOf(globalMedia, "color"), "scoped @media isolated");

// :host(.active) applies only when the host has the class.
card.classList.add("active");
assert(styleOf(card, "color") === "rgb(1, 2, 3)", ":host(.active) matches host");

// Cross-component isolation: my-badge's rules cannot color my-card's children.
const badgeInner = document.querySelector("my-badge")!.firstElementChild!;
assert(styleOf(badgeInner, "color") === "rgb(10, 11, 12)", "badge shadow CSS");
assert(styleOf(inner, "color") === "rgb(0, 0, 255)", "badge CSS did not leak into card");

// Dynamic appendChild automatically scopes new nodes.
const added = document.createElement("p");
added.setAttribute("class", "a");
card.shadowRoot!.appendChild(added);
assert(added.getAttribute("data-bz-scope") === "bz-my-card", "appendChild auto-scopes");
assert(styleOf(added, "color") === "rgb(0, 0, 255)", "appendChild inherits scoped CSS");

// ::slotted styles light DOM children without scoping them.
const light = document.querySelector("my-slot")!.firstElementChild!;
assert(light.getAttribute("class") === "light", "light DOM child present");
assert(light.getAttribute("data-bz-scope") === null, "light DOM child not scoped");
assert(styleOf(light, "color") === "rgb(13, 14, 15)", "::slotted styles light child");

// Closed shadow roots work but are not exposed on the host.
const closed = document.querySelector("my-closed")!;
assert(closed.shadowRoot === null, "closed shadowRoot hidden");
assert(closed.firstElementChild!.getAttribute("data-bz-scope") === "bz-my-closed", "closed shadow still scoped");
assert(styleOf(closed.firstElementChild!, "color") === "rgb(16, 17, 18)", "closed shadow CSS");

// Re-attaching a shadow root must throw.
let threw = false;
try {
  card.attachShadow({ mode: "open" });
} catch (_e) {
  threw = true;
}
assert(threw, "duplicate attachShadow must throw");

// One stylesheet per component tag, not per instance.
const head = document.querySelector("head")!;
// One global stylesheet from init({ css }) plus one per component tag.
assert(head.querySelectorAll("style").length === 5, "one stylesheet per tag + global");

doc.resolve();
const rgba = new Uint8Array(800 * 600 * 4);
assert(blitzDocumentRender(doc.handle, rgba) === rgba.length, "render succeeded");
let blue = 0;
for (let i = 0; i < rgba.length; i += 4) {
  if (rgba[i + 2] > 180 && rgba[i] < 80 && rgba[i + 1] < 80) blue++;
}
assert(blue > 100, "shadow-styled content rendered");

// Scoped :hover is resolved by Stylo on the injected <style>.
const rect = inner.getBoundingClientRect();
doc.dispatchPointer(3, rect.x + rect.width / 2, rect.y + rect.height / 2, 0, 0);
doc.resolve(16);
assert(styleOf(inner, "color") === "rgb(255, 255, 0)", "scoped :hover applies");
assert(styleOf(outer, "color") === "rgb(255, 0, 0)", "scoped :hover does not leak outside");

console.log("Shadow DOM verify passed (" + blue + " blue px)");
