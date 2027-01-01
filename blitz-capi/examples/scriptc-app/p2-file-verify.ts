/// <reference path="./blitz.d.ts" />
// End-to-end verification of file selection: native dialog override, File/FileList,
// change event, preventDefault, and virtual file bytes.

import {
  document,
  init,
  registerVirtualFile,
  setFileDialogResult,
} from "./dom.ts";

init({
  html: `<!doctype html><html><body><input id="f" type="file" multiple accept=".txt,.md"></body></html>`,
});

registerVirtualFile("/virtual/hello.txt", "hello from file");
registerVirtualFile("/virtual/notes.md", "# notes");
setFileDialogResult(["/virtual/hello.txt", "/virtual/notes.md"]);

const input = document.getElementById("f");
if (input === null) throw new Error("missing file input");

let changeCount = 0;
input.addEventListener("change", (_ev) => {
  changeCount++;
  const files = input.files;
  console.log("change:", changeCount, "count:", files.length);
  console.log("value:", input.value);
  const first = files[0];
  const second = files.item(1);
  console.log("first:", first.name, first.type, first.size);
  if (second !== null) console.log("second:", second.name, second.type, second.size);
  first.text().then((text: string) => {
    console.log("first text:", text);
  });
  first.arrayBuffer().then((buf: ArrayBuffer) => {
    console.log("first bytes:", buf.byteLength);
  });
});

input.click();
console.log("sync change count:", changeCount);

// A cancelled click must not open the picker or emit `change`.
setFileDialogResult(["/virtual/cancelled.txt"]);
input.addEventListener("click", (ev) => {
  ev.preventDefault();
});
input.click();
console.log("after preventDefault change count:", changeCount);
setFileDialogResult(null);
console.log("p2-file-verify done");
