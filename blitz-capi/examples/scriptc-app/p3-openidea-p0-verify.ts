/// <reference path="./blitz.d.ts" />
//! Verification of Web Storage, dataset, window semantics, timers and event constructors
//! required by the OpenIDEA Web front-end.

import {
  CustomEvent as DomCustomEvent,
  Event as DomEvent,
  KeyboardEvent,
  MouseEvent,
  StorageEvent,
  document,
  init,
  localStorage,
  sessionStorage,
  window,
} from "./dom.ts";

init({ html: "<!doctype html><html><body><div id=\"app\" data-theme=\"light\"></div></body></html>" });

function fail(message: string): never {
  throw new Error(message);
}

// 1. dataset reads/writes data-* attributes
const app = document.getElementById("app");
if (app === null) fail("missing #app");
if (app.dataset.theme !== "light") fail("dataset.theme read failed");
app.dataset.colorTheme = "solarized";
if (app.getAttribute("data-color-theme") !== "solarized") fail("dataset.colorTheme write failed");
app.dataset.boot = "failed";
if (app.dataset.boot !== "failed" || !app.dataset.has("boot")) fail("dataset.has failed");
app.dataset.delete("boot");
if (app.dataset.boot !== null || app.hasAttribute("data-boot")) fail("dataset.delete failed");
app.dataset.set("customName", "42");
if (app.dataset.get("customName") !== "42") fail("dataset generic access failed");
console.log("dataset: OK");

// 2. localStorage / sessionStorage
localStorage.setItem("openidea.theme", JSON.stringify({ theme: "dark" }));
if (window.localStorage.getItem("openidea.theme") !== JSON.stringify({ theme: "dark" })) {
  fail("localStorage / window.localStorage mismatch");
}
sessionStorage.setItem("openidea.bootReloaded", "1");
if (window.sessionStorage.getItem("openidea.bootReloaded") !== "1" || sessionStorage.length !== 1) {
  fail("sessionStorage failed");
}
console.log("storage keys:", localStorage.length, sessionStorage.key(0));
localStorage.removeItem("openidea.theme");
sessionStorage.clear();
if (localStorage.length !== 0 || sessionStorage.getItem("openidea.bootReloaded") !== null) fail("storage clear failed");
console.log("storage: OK");

// 3. window.top / self / parent and document visibility
if (window.top !== window || window.self !== window || window.parent !== window) {
  fail("window.top/self/parent semantics failed");
}
if (document.hidden || document.visibilityState !== "visible") fail("document visibility failed");
console.log("window semantics: OK");

// 4. window timers
let timedOut = false;
const timerId = window.setTimeout(() => { timedOut = true; }, 1);
let intervalCount = 0;
const intervalId = window.setInterval(() => { intervalCount++; }, 1);
window.clearInterval(intervalId);
window.clearTimeout(timerId);
if (timedOut || intervalCount !== 0) fail("window timer cancel failed");
console.log("window timers: OK");

// 5. standard event constructors and dispatch
let seenCustom: unknown = null;
let seenKey = "";
let seenMouse = -1;
window.addEventListener("openidea:boot-ready", (event) => {
  seenCustom = event.detail;
});
window.addEventListener("keydown", (event) => {
  seenKey = event.key === null ? "" : event.key;
});
window.addEventListener("click", (event) => {
  seenMouse = event.clientX;
});
const custom = new DomCustomEvent("openidea:boot-ready", { detail: { ready: true } });
window.dispatchEvent(custom);
window.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", code: "Enter" }));
window.dispatchEvent(new MouseEvent("click", { clientX: 42, clientY: 7, button: 0 }));
if (seenCustom === null || window.dispatchEvent(new DomEvent("openidea:ping")) !== true) {
  fail("CustomEvent / Event dispatch failed");
}
if (seenKey !== "Enter" || seenMouse !== 42) fail("KeyboardEvent / MouseEvent dispatch failed");
const se = new StorageEvent("storage", { key: "theme", oldValue: "light", newValue: "dark" });
window.dispatchEvent(se);
if (se.key !== "theme" || se.newValue !== "dark") fail("StorageEvent fields failed");
console.log("event constructors: OK");

// 6. host-built Event adapter
let webDetail: unknown = null;
window.addEventListener("web:ready", (event) => {
  webDetail = event.detail;
});
window.dispatchWebEvent(new CustomEvent("web:ready", { detail: "from-global" }));
if (webDetail !== "from-global") fail("dispatchWebEvent failed");
console.log("dispatchWebEvent: OK");
console.log("p3-openidea-p0-verify done");
