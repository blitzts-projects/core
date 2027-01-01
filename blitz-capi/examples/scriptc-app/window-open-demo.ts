/// <reference path="./blitz.d.ts" />
//! Web-compatible `window.open` demo: URL, target, features, opener, close, rAF isolation.

import {
  document,
  window,
  init,
  openWindows,
  registerWindowContent,
  open,
} from "./dom.ts";

init({
  html: "<!doctype html><html><head><title>Main</title></head><body></body></html>",
  url: "https://app.example.com/",
  width: 640,
  height: 400,
});

registerWindowContent(
  "https://app.example.com/about",
  "<!doctype html><html><head><title>About</title></head><body style='background:rgb(255,240,240)'><h1>About page</h1></body></html>",
);
registerWindowContent(
  "https://app.example.com/contact",
  "<!doctype html><html><head><title>Contact</title></head><body style='background:rgb(240,255,240)'><h1>Contact page</h1></body></html>",
);

const first = window.open("https://app.example.com/about", "_blank", "width=420,height=280,left=30,top=40,popup=yes");
if (first === null) throw new Error("window.open returned null");
if (first === window) throw new Error("_blank must create a new window");
if (first.opener !== window) throw new Error("opener must be the calling window");
if (first.name !== "") throw new Error("default _blank window name must be empty");
if (!first.popup || first.left !== 30 || first.topOffset !== 40) throw new Error("features not parsed");
if (first.innerWidth !== 420 || first.innerHeight !== 280) throw new Error("viewport not applied");
if (first.document.URL !== "https://app.example.com/about") throw new Error("new window URL mismatch");
if (first.location.href !== "https://app.example.com/about") throw new Error("new window location mismatch");
if (first.document.title !== "About") throw new Error("new window title mismatch");
if (first.document.body === null) throw new Error("new window body missing");
if (!first.closed && !first.focused) throw new Error("new window should be focused");
console.log("open about:", first.document.URL, "title:", first.document.title, "viewport:", first.innerWidth, "x", first.innerHeight);

// Relative URL resolves against the opener's URL.
const blank = open("popup.html", "_blank", "noopener");
if (blank === null) throw new Error("relative open returned null");
if (blank.location.href !== "https://app.example.com/popup.html") throw new Error("relative URL not resolved");
if (blank.opener !== null) throw new Error("noopener must clear opener");
if (blank.document.title !== "about:blank") throw new Error("unregistered URL should load about:blank");
console.log("open relative blank:", blank.location.href, "opener:", blank.opener);

// Named windows are reused and navigated.
const named = window.open("https://app.example.com/about", "details");
if (named === null) throw new Error("named open returned null");
if (named.name !== "details") throw new Error("window name not set");
const same = window.open("https://app.example.com/contact", "details");
if (same !== named) throw new Error("named window must be reused");
if (named.document.URL !== "https://app.example.com/contact") throw new Error("named navigation failed");
if (named.document.title !== "Contact") throw new Error("named navigation did not replace document");
console.log("named reuse:", named.name, named.document.URL, named.document.title);

// Closing removes the window from the registry and clears its state.
named.close();
if (!named.closed) throw new Error("close must mark closed");
if (openWindows.indexOf(named) !== -1) throw new Error("closed window still registered");
named.close(); // idempotent
console.log("open windows:", openWindows.length);

// Independent rAF ID spaces: both windows queue a frame at the same engine-local ID.
let mainFrames = 0;
let childFrames = 0;
window.requestAnimationFrame(() => { mainFrames++; });
first.requestAnimationFrame(() => { childFrames++; });
window.runAnimationFrame(100);
first.runAnimationFrame(100);
if (mainFrames !== 1 || childFrames !== 1) throw new Error("rAF callbacks collided or were lost");
console.log("rAF isolated:", mainFrames, childFrames);

// _self navigates the calling window in place.
const selfResult = window.open("about:blank", "_self");
if (selfResult !== window) throw new Error("_self must return the calling window");
if (window.location.href !== "about:blank") throw new Error("_self navigation failed");
if (document !== window.document) throw new Error("global document must follow _self navigation");
console.log("_self:", window.location.href, "title:", document.title);

// Render the opened window to verify its own layout/paint pipeline.
const pixels = new Uint8Array(420 * 280 * 4);
first.document.resolve(0);
const rendered = first.document.render(pixels);
if (rendered <= 0) throw new Error("opened window failed to render");
let nonTransparent = 0;
for (let i = 3; i < rendered; i += 4) {
  if (pixels[i] !== 0) nonTransparent++;
}
console.log("opened window pixels:", rendered, "non-transparent:", nonTransparent);
if (nonTransparent === 0) throw new Error("opened window rendered nothing");

first.close();
blank.close();
console.log("window.open OK");
