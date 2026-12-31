/// <reference path="./blitz.d.ts" />
// End-to-end verification of ResizeObserver, IntersectionObserver,
// MutationObserver and matchMedia over rAF-driven polling.

import { document, init, window } from "./dom.ts";
import {
  IntersectionObserver,
  MUTATION_ATTRIBUTES,
  MUTATION_CHARACTER_DATA,
  MUTATION_CHILD_LIST,
  MutationObserver,
  ResizeObserver,
  matchMedia,
} from "./observers.ts";

init({
  html: `<!doctype html>
<html><body><div id="box" style="width: 100px; height: 100px; background-color: rgb(10, 20, 30);">hello</div></body></html>`,
  width: 800,
  height: 600,
});

const body = document.body;
const box = document.getElementById("box");
if (body === null || box === null) throw new Error("missing nodes");
document.resolve();

// ResizeObserver
const resizeLog: string[] = [];
const ro = new ResizeObserver((entries) => {
  for (let i = 0; i < entries.length; i++) {
    resizeLog.push(
      entries[i].target.id + ":" +
      entries[i].contentRect.width + "x" + entries[i].contentRect.height,
    );
  }
});
ro.observe(box);
window.runAnimationFrame();
box.style.width = "200px";
document.resolve();
window.runAnimationFrame();
console.log("resize:", resizeLog.join(" | "));
ro.disconnect();

// IntersectionObserver
const interLog: string[] = [];
const io = new IntersectionObserver((entries) => {
  for (let i = 0; i < entries.length; i++) {
    interLog.push(
      entries[i].isIntersecting + ":" + Math.round(entries[i].intersectionRatio * 100),
    );
  }
}, { root: null, threshold: 0.5 });
io.observe(box);
window.runAnimationFrame();
box.style.position = "absolute";
box.style.top = "900px";
document.resolve();
window.runAnimationFrame();
console.log("intersection:", interLog.join(" | "));
io.disconnect();

// MutationObserver (subtree + attributeFilter)
const mutLog: string[] = [];
const mo = new MutationObserver((records) => {
  for (let i = 0; i < records.length; i++) {
    const r = records[i];
    mutLog.push(r.type + ":" + r.target.nodeName + ":" + r.attributeName);
  }
});
mo.observe(body, {
  childList: true,
  subtree: true,
  attributes: true,
  attributeFilter: ["data-x"],
});
const added = document.createElement("span");
body.appendChild(added);
added.setAttribute("data-x", "1");
added.setAttribute("id", "ignored");
added.textContent = "hi";
window.runAnimationFrame();
console.log("mutation:", mutLog.join(" | "));
console.log("mutation types:", MUTATION_CHILD_LIST, MUTATION_ATTRIBUTES, MUTATION_CHARACTER_DATA);
const taken = mo.takeRecords();
console.log("takeRecords:", taken.length);
mo.disconnect();

// matchMedia
const mq = matchMedia("(min-width: 500px)");
let mqChanges = 0;
mq.addEventListener("change", () => { mqChanges++; });
console.log("mq initial:", mq.matches);
document.setViewport(400, 600);
window.runAnimationFrame();
console.log("mq after:", mq.matches, "changes:", mqChanges);
console.log("p0-observers-verify done");
