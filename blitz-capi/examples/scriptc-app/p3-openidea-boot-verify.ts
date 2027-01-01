/// <reference path="./blitz.d.ts" />
//! Runs the startup path of OpenIDEA's `public/boot.js` against the Blitz DOM stack.
//! Bare globals (`localStorage`, `sessionStorage`) are rewritten to `window.*`,
//! matching the codemod required by ScriptC's static global symbol table.

import { document, init, window } from "./dom.ts";

init({
  html: "<!doctype html><html lang=\"en\" data-theme=\"light\"><head><title>OpenIDEA</title></head>"
    + "<body><div id=\"root\"></div><div id=\"splash\" class=\"splash\"></div></body></html>",
});

function fail(message: string): never {
  throw new Error(message);
}

interface ThemeState {
  theme?: string;
  contrast?: string;
  colorTheme?: string;
  frame?: string;
  fg?: string;
  accent?: string;
}

// main.tsx: `window === window.top` decides whether this is the top-level window.
if (window !== window.top) fail("window.top != window");

// boot.js: reload guard via sessionStorage.
const RELOADED = "openidea.bootReloaded";
if (window.sessionStorage.getItem(RELOADED) !== null) fail("unexpected reload marker");
window.sessionStorage.setItem(RELOADED, "1");
window.sessionStorage.removeItem(RELOADED);

// boot.js: restore last theme from localStorage and set data-* attributes.
window.localStorage.setItem("openidea.theme", JSON.stringify({
  theme: "dark", contrast: "high", colorTheme: "solarized",
  frame: "#26282c", fg: "#8c8f95", accent: "#3871e1",
}));
const last = JSON.parse(window.localStorage.getItem("openidea.theme") ?? "null") as ThemeState;
const root = document.documentElement;
if (root === null) fail("missing documentElement");
if (last.theme !== undefined) root.dataset.theme = last.theme;
if (last.contrast !== undefined) root.dataset.contrast = last.contrast;
if (typeof last.colorTheme === "string" && /^[a-z][a-z0-9-]*$/.test(last.colorTheme)) {
  root.dataset.colorTheme = last.colorTheme;
}
if (root.dataset.theme !== "dark" || root.dataset.contrast !== "high" || root.dataset.colorTheme !== "solarized") {
  fail("boot theme restore failed");
}

// boot.js: inject a plugin theme stylesheet into <head>.
const style = document.createElement("style");
style.id = "openidea-plugin-theme";
style.textContent = ":root { --accent: #3871e1; }";
document.head?.appendChild(style);
const injected = document.head === null ? null : document.head.querySelector("#openidea-plugin-theme");
if (injected === null || injected.textContent !== ":root { --accent: #3871e1; }") fail("boot stylesheet injection failed");

// boot.js: startup timeout armed by window.setTimeout, cleared on boot-ready.
let timedOut = false;
let readyEvents = 0;
window.addEventListener("openidea:boot-ready", () => { readyEvents++; });
const timer = window.setTimeout(() => { timedOut = true; }, 30);
window.dispatchWebEvent(new CustomEvent("openidea:boot-ready", { detail: "ready" }));
window.clearTimeout(timer);
await new Promise<void>((resolve) => setTimeout(resolve, 40));
if (timedOut || readyEvents !== 1) fail("boot-ready event / timer failed");

// boot.js: navigator.language and navigator.userAgent for error diagnostics.
if (window.navigator.language !== "en-US" || window.navigator.userAgent.length === 0) {
  fail("boot navigator failed");
}

// splash-icon.js: read customAppIcon from localStorage.
if (window.localStorage.getItem("openidea.customAppIcon") !== null) fail("unexpected custom icon");
console.log("boot.js startup path: OK");
console.log("p3-openidea-boot-verify done");
