/// <reference path="./blitz.d.ts" />
// End-to-end verification of file-input UA button, multipart form upload,
// submit/reset events with preventDefault, and reset clearing selected files.

import {
  document,
  init,
  registerVirtualFile,
  serializeForm,
  setFileDialogResult,
  window,
} from "./dom.ts";

init({
  html: `<!doctype html><html><body>
    <form id="f" action="http://127.0.0.1:18765/form" method="post" enctype="multipart/form-data">
      <input id="title" name="title" type="text" value="default-title">
      <input id="file" name="upload" type="file" multiple accept=".txt,.md">
      <button id="go" type="submit">Send</button>
      <button id="rst" type="reset">Clear</button>
    </form>
  </body></html>`,
});

registerVirtualFile("/virtual/alpha.txt", "alpha content");
registerVirtualFile("/virtual/beta.md", "# beta");

const form = document.getElementById("f");
const title = document.getElementById("title");
const file = document.getElementById("file");
const go = document.getElementById("go");
const rst = document.getElementById("rst");
if (form === null || title === null || file === null || go === null || rst === null) {
  throw new Error("missing form controls");
}

const ua = file.children;
console.log("ua children:", ua.length, ua[0].tagName, ua[0].textContent, ua[1].tagName, ua[1].textContent);
if (ua.length !== 2 || ua[0].tagName !== "BUTTON" || ua[0].textContent !== "Browse" || ua[1].tagName !== "LABEL" || ua[1].textContent !== "No File Selected") {
  throw new Error("bad file input UA subtree");
}

let changeCount = 0;
let submitCount = 0;
let resetCount = 0;
let preventSubmit = false;

file.addEventListener("change", (_ev) => {
  changeCount++;
  console.log("change:", changeCount, "files:", file.files.length, "label:", ua[1].textContent);
});
form.addEventListener("submit", (ev) => {
  submitCount++;
  if (preventSubmit) ev.preventDefault();
});
form.addEventListener("reset", (_ev) => {
  resetCount++;
});

setFileDialogResult(["/virtual/alpha.txt", "/virtual/beta.md"]);
file.click();
const labelAfterSelect: string = ua[1].textContent;
const countAfterSelect: number = file.files.length;
if (changeCount !== 1 || countAfterSelect !== 2 || labelAfterSelect !== "2 Files Selected") {
  throw new Error("file selection did not update UA label");
}
console.log("value:", file.value);

// Multipart serialization must include text fields, both filenames and file bytes.
const serialized = serializeForm(form);
console.log("multipart:", serialized.includes("multipart/form-data"), serialized.includes("filename="), serialized.includes("alpha.txt"), serialized.includes("alpha content"), serialized.includes("beta.md"), serialized.includes("# beta"));
if (!serialized.includes("multipart/form-data") || !serialized.includes("filename=") || !serialized.includes("alpha.txt") || !serialized.includes("alpha content") || !serialized.includes("beta.md") || !serialized.includes("# beta")) {
  throw new Error("multipart serialization missing entries");
}

// Submit button click fires `submit` and sends the real HTTP POST.
title.value = "edited-title";
console.log("title before submit:", title.value, "attr:", title.getAttribute("value"));
go.click();
console.log("submit after click:", submitCount);

// preventDefault on `submit` must suppress the HTTP request.
preventSubmit = true;
const before = submitCount;
go.click();
console.log("submit prevented:", submitCount - before);

// requestSubmit() fires `submit` too; reset() clears files and restores defaults.
preventSubmit = false;
form.requestSubmit();
form.reset();
const labelAfterReset: string = ua[1].textContent;
const countAfterReset: number = file.files.length;
console.log("reset count:", resetCount, "files:", countAfterReset, "label:", labelAfterReset, "title:", title.value);
if (resetCount < 1 || countAfterReset !== 0 || labelAfterReset !== "No File Selected" || title.value !== "default-title") {
  throw new Error("form reset did not restore state");
}

rst.click();
console.log("reset after button:", resetCount, "label:", ua[1].textContent);
setFileDialogResult(null);

// Give the background HTTP threads time to deliver the multipart POSTs.
async function waitForUploads(): Promise<void> {
  const end = performance.now() + 500;
  while (performance.now() < end) {
    window.drainFetches();
    await new Promise<void>((resolve) => setTimeout(resolve, 10));
  }
  window.drainFetches();
}
waitForUploads().then(() => {
  console.log("p2-form-verify done");
});
