/// <reference path="./blitz.d.ts" />
// End-to-end verification of Blitz's NetProvider bridge: external CSS and image.

import {
  document,
  window,
  init,
  registerResourceContent,
  setResourceLoader,
  loadResource,
} from "./dom.ts";

registerResourceContent(
  "http://localhost/extra.css",
  "body { background-color: rgb(1, 2, 3); } #pic { opacity: 0.75; }",
);
registerResourceContent(
  "http://localhost/icon.svg",
  `<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12"><rect width="12" height="12" fill="red"/></svg>`,
);

let loaderCalls = 0;
setResourceLoader((url: string): string | null => {
  loaderCalls++;
  if (url === "http://localhost/from-loader.css") return "#pic { border-width: 2px; }";
  return null;
});

init({
  html: `<!doctype html>
<html><head><link rel="stylesheet" href="extra.css"></head>
<body><img id="pic" src="icon.svg" width="12" height="12"></body></html>`,
  width: 800,
  height: 600,
});

document.resolve();
const body = document.body;
const pic = document.getElementById("pic");
if (body === null || pic === null) throw new Error("missing nodes");

const bg = window.getComputedStyle(body).getPropertyValue("background-color");
const opacity = window.getComputedStyle(pic).getPropertyValue("opacity");
console.log("external css background:", bg);
console.log("external css opacity:", opacity);
console.log("registered svg bytes:", loadResource("http://localhost/icon.svg") !== null ? 1 : 0);
console.log("loader bytes:", loadResource("http://localhost/from-loader.css") !== null ? 1 : 0);
console.log("p0-resource-verify done");
