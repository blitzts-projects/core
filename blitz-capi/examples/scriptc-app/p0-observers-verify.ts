/// <reference path="./blitz.d.ts" />
// End-to-end verification of push-driven ResizeObserver, IntersectionObserver,
// MutationObserver and matchMedia. No rAF polling: observers update when
// `document.resolve()` pushes a layout notification.

import { document, init, window } from "./dom.ts";
import {
  IntersectionObserver,
  MUTATION_ATTRIBUTES,
  MUTATION_CHARACTER_DATA,
  MUTATION_CHILD_LIST,
  MutationObserver,
  ResizeObserver,
  matchMedia,
  observerMetrics,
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
box.style.width = "200px";
document.resolve();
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
box.style.position = "absolute";
box.style.top = "900px";
document.resolve();
console.log("intersection:", interLog.join(" | "));
io.disconnect();

// MutationObserver (subtree + attributeFilter, batched in a microtask)
console.log("mutation types:", MUTATION_CHILD_LIST, MUTATION_ATTRIBUTES, MUTATION_CHARACTER_DATA);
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

setTimeout(() => {
  console.log("mutation:", mutLog.join(" | "));
  mo.disconnect();

  const takenObserver = new MutationObserver(() => {});
  takenObserver.observe(body, { childList: true });
  const probe = document.createElement("i");
  body.appendChild(probe);
  const taken = takenObserver.takeRecords();
  console.log("takeRecords:", taken.length);
  takenObserver.disconnect();

  // matchMedia
  const mq = matchMedia("(min-width: 500px)");
  let mqChanges = 0;
  mq.addEventListener("change", () => { mqChanges++; });
  console.log("mq initial:", mq.matches);
  document.setViewport(400, 600);
  document.resolve();
  console.log("mq after:", mq.matches, "changes:", mqChanges);
  mq.disconnect();

  // Idle cost: with no active observers, repeated resolves push zero
  // notifications and perform zero observer layout queries.
  const before = {
    notifications: observerMetrics.layoutNotifications,
    checks: observerMetrics.layoutChecks,
    rects: observerMetrics.rectQueries,
  };
  for (let i = 0; i < 10; i++) document.resolve();
  console.log(
    "idle resolves:",
    observerMetrics.layoutNotifications - before.notifications,
    observerMetrics.layoutChecks - before.checks,
    observerMetrics.rectQueries - before.rects,
  );

  // Active observer with unchanged layout: zero pushes and zero rect queries.
  const ro2 = new ResizeObserver(() => {});
  ro2.observe(box);
  document.resolve(); // consume Blitz's initial `last_size: None` notification
  const activeBefore = observerMetrics.rectQueries;
  window.runAnimationFrame();
  for (let i = 0; i < 10; i++) document.resolve();
  console.log("active idle queries:", observerMetrics.rectQueries - activeBefore);
  box.style.height = "120px";
  document.resolve();
  console.log("after real resize queries:", observerMetrics.rectQueries - activeBefore);
  ro2.disconnect();
  console.log("p0-observers-verify done");
}, 0);
