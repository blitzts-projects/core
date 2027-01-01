/// <reference path="./blitz.d.ts" />
//! Verification of inline SVG and `<img src="*.svg">` rendering.
//! Guards `blitz-paint/svg` (disabled by the workspace's `default-features = false`).

import { document, init, registerResourceContent } from "./dom.ts";

function fail(message: string): never {
  throw new Error(message);
}

const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">'
  + '<rect width="100" height="100" fill="red"/></svg>';
registerResourceContent("http://localhost/red.svg", svg);
registerResourceContent("data:image/svg+xml;base64," + btoa(svg), svg);

init({
  html: "<html><body style=\"background:#eeeeee\">"
    + "<svg id=\"rect\" width=\"100\" height=\"100\" viewBox=\"0 0 100 100\">"
    + "<rect width=\"100\" height=\"100\" fill=\"red\"/></svg>"
    + "<svg id=\"path\" width=\"100\" height=\"100\" viewBox=\"0 0 100 100\">"
    + "<path d=\"M10 10 L90 90\" stroke=\"blue\" stroke-width=\"10\" fill=\"none\"/></svg>"
    + "<svg id=\"current\" width=\"100\" height=\"100\" viewBox=\"0 0 100 100\">"
    + "<path d=\"M10 10 L90 90\" stroke=\"currentColor\" stroke-width=\"10\" fill=\"none\"/></svg>"
    + "<img id=\"img-url\" src=\"http://localhost/red.svg\" width=\"100\" height=\"100\"/>"
    + "<img id=\"img-data\" src=\"data:image/svg+xml;base64," + btoa(svg)
    + "\" width=\"100\" height=\"100\"/>"
    + "</body></html>",
  width: 600,
  height: 150,
});
for (let i = 0; i < 6; i++) document.resolve(16 + i * 16);

const rgba = new Uint8Array(600 * 150 * 4);
const count = blitzDocumentRender(document.handle, rgba);
if (count !== rgba.length) fail("render failed: " + count);

let red = 0;
let blue = 0;
let dark = 0;
for (let i = 0; i < rgba.length; i += 4) {
  const r = rgba[i];
  const g = rgba[i + 1];
  const b = rgba[i + 2];
  if (r > 200 && g < 60 && b < 60) red++;
  if (b > 150 && r < 60 && g < 60) blue++;
  if (r < 60 && g < 60 && b < 60) dark++;
}
console.log("SVG pixels: red=" + red + " blue=" + blue + " dark=" + dark);
// Inline rect + <img src="*.svg"> + data: URI SVG: three 100x100 red squares.
if (red < 25000) fail("inline SVG or <img> SVG did not render");
if (blue < 500) fail("inline SVG path stroke did not render");
if (dark < 500) fail("inline SVG currentColor did not render");
console.log("p3-svg-verify done");
