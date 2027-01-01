/// <reference path="./blitz.d.ts" />
//! Verification of P1 editor/DOM APIs needed by the OpenIDEA Web front-end.

import {
  Blob,
  CSS,
  DOMParser,
  Image as DomImage,
  FileReader,
  SHOW_ELEMENT,
  SHOW_TEXT,
  TreeWalker,
  XMLSerializer,
  URLSearchParams,
  document,
  init,
  navigator,
  window,
} from "./dom.ts";

init({
  html: "<!doctype html><html><body><div id=\"box\" style=\"width:100px;height:100px\">"
    + "<span id=\"a\">hello</span><span id=\"b\">world</span></div></body></html>",
  width: 800,
  height: 600,
});
document.resolve(16);

function fail(message: string): never {
  throw new Error(message);
}

// 1. navigator / CSS.escape / URLSearchParams
if (navigator.language !== "en-US" || window.navigator !== navigator) fail("navigator failed");
if (CSS.escape("a.b#c") !== "a\\2e b\\23 c") fail("CSS.escape failed");
const params = new URLSearchParams("a=1&b=hello+world&a=2");
if (params.get("a") !== "1" || params.getAll("a").length !== 2 || params.get("b") !== "hello world") {
  fail("URLSearchParams parse failed");
}
params.set("a", "9");
if (params.toString() !== "a=9&b=hello+world") fail("URLSearchParams serialization failed");
console.log("navigator / CSS / URLSearchParams: OK");

// 2. FileReader
let readerText = "";
const reader = new FileReader();
reader.onload = () => { readerText = reader.result as string; };
reader.readAsText(new Blob(["file-reader-ok"]));
await new Promise<void>((resolve) => setTimeout(resolve, 5));
if (readerText !== "file-reader-ok") fail("FileReader.readAsText failed");
console.log("FileReader: OK");

// 3. elementFromPoint (C ABI hit test)
const hit = document.elementFromPoint(10, 10);
console.log("elementFromPoint:", hit === null ? "null" : hit.tagName, hit === null ? "" : hit.id);
if (hit === null || hit.id !== "a") fail("elementFromPoint returned wrong element");

// 4. Range / Selection
const box = document.getElementById("box");
const spanA = document.getElementById("a");
if (box === null || spanA === null) fail("missing layout fixtures");
const range = document.createRange();
range.selectNodeContents(spanA);
const first = spanA.firstChild;
if (first === null) fail("missing text node");
range.setStart(first, 1);
range.setEnd(first, 4);
if (range.toString() !== "ell") fail("Range.toString failed: " + range.toString());
const selection = window.getSelection();
selection.removeAllRanges();
selection.addRange(range);
if (selection.rangeCount !== 1 || selection.toString() !== "ell" || selection.isCollapsed) {
  fail("Selection API failed");
}
selection.collapse(first, 2);
if (!selection.isCollapsed || selection.anchorOffset !== 2) fail("Selection.collapse failed");
console.log("Range / Selection: OK");

// 5. TreeWalker / NodeIterator
const walker = new TreeWalker(box, SHOW_ELEMENT);
let elements = 0;
while (walker.nextNode() !== null) elements++;
if (elements !== 2) fail("TreeWalker SHOW_ELEMENT count: " + String(elements));
const textWalker = document.createTreeWalker(box, SHOW_TEXT);
let texts = 0;
while (textWalker.nextNode() !== null) texts++;
if (texts !== 2) fail("TreeWalker SHOW_TEXT count: " + String(texts));
const iterator = document.createNodeIterator(box, SHOW_ELEMENT);
let iterated = 0;
while (iterator.nextNode() !== null) iterated++;
if (iterated !== 2) fail("NodeIterator count: " + String(iterated));
console.log("TreeWalker / NodeIterator: OK");

// 6. DOMParser / XMLSerializer / fonts / implementation / createElementNS / execCommand
const parsed = new DOMParser().parseFromString("<html><body><p id=\"p\">parsed</p></body></html>");
const p = parsed.getElementById("p");
if (p === null || p.textContent !== "parsed") fail("DOMParser failed");
const serialized = new XMLSerializer().serializeToString(box);
if (!serialized.includes("<span>hello</span>")) fail("XMLSerializer failed: " + serialized);
if (!document.fonts.check("12px sans-serif") || !document.implementation.hasFeature()) {
  fail("document.fonts / implementation failed");
}
const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
if (svg.tagName !== "SVG") fail("createElementNS failed");
if (!document.queryCommandSupported("insertText") || !document.execCommand("insertText", false, "x")) {
  fail("execCommand failed");
}
const image = new DomImage(16, 16);
image.src = "icon.png";
if (image.width !== 16 || image.src !== "icon.png") fail("Image failed");
console.log("DOMParser / XMLSerializer / misc: OK");
console.log("p3-openidea-p1-verify done");
