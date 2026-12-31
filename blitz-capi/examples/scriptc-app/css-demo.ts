/// <reference path="./blitz.d.ts" />
// Author stylesheet via init({ css }): selector cascade, sibling combinators,
// :hover / :active are resolved by Blitz's Stylo engine.

import { document, window, init } from "./dom.ts";
import { APP_CSS } from "./css-demo.generated.ts";

init({
  html: "<!doctype html><html><head><title>CSS demo</title></head><body></body></html>",
  css: APP_CSS,
  width: 800,
  height: 600,
});

const list = document.createElement("div");
for (let i = 0; i < 3; i++) {
  const row = document.createElement("div");
  row.className = "item";
  row.textContent = "row " + i.toString();
  list.appendChild(row);
}
const btn = document.createElement("div");
btn.className = "btn primary";
btn.textContent = "Hover / Press me";
list.appendChild(btn);
document.body!.appendChild(list);

document.resolve(0);
console.log("row[0] background:", window.getComputedStyle(list.children[0]).backgroundColor);
console.log("row[1] background:", window.getComputedStyle(list.children[1]).backgroundColor);
console.log("row[2] background:", window.getComputedStyle(list.children[2]).backgroundColor);

// Simulate pointer move + down over the button to exercise :hover / :active.
const rect = btn.getBoundingClientRect();
const cx = rect.x + rect.width / 2;
const cy = rect.y + rect.height / 2;
console.log("btn rect:", rect.x, rect.y, rect.width, rect.height);
console.log("btn background initial:", window.getComputedStyle(btn).backgroundColor);
document.dispatchPointer(3, cx, cy, 0, 0);
document.resolve(16);
console.log("btn background hover:", window.getComputedStyle(btn).backgroundColor);
document.dispatchPointer(1, cx, cy, 0, 0);
document.resolve(32);
console.log("btn background active:", window.getComputedStyle(btn).backgroundColor);
document.dispatchPointer(2, cx, cy, 0, 0);
document.resolve(48);
console.log("btn background release:", window.getComputedStyle(btn).backgroundColor);

document.savePng("/tmp/css-demo.png");
document.destroy();
