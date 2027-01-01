/// <reference path="./blitz.d.ts" />
//! End-to-end verification of Blob, FormData, AbortController/AbortSignal and
//! their integration with fetch() against the local HTTP test server.

import {
  AbortController,
  AbortError,
  AbortSignal,
  Blob,
  FormData,
  Request,
  document,
  fetch,
  init,
  isAbortError,
  registerVirtualFile,
  setFileDialogResult,
  window,
} from "./dom.ts";

init({
  html: `<!doctype html><html><body>
    <form id="f" action="http://127.0.0.1:18765/form" method="post" enctype="multipart/form-data">
      <input id="title" name="title" type="text" value="default-title">
      <input id="file" name="upload" type="file" multiple accept=".txt,.md">
      <button id="go" type="submit">Send</button>
    </form>
  </body></html>`,
});

const BASE = "http://127.0.0.1:18765";
registerVirtualFile("/virtual/alpha.txt", "alpha content");
registerVirtualFile("/virtual/beta.md", "# beta");

interface UploadEcho {
  contentType: string;
  body: string;
}

interface EchoPayload {
  received: string;
}

let done = false;
let pumpError: Error | null = null;

async function pump(limitMs: number): Promise<void> {
  const end = performance.now() + limitMs;
  while (!done && performance.now() < end) {
    window.drainFetches();
    await new Promise<void>((resolve) => setTimeout(resolve, 5));
  }
  window.drainFetches();
}

function fail(message: string): never {
  throw new Error(message);
}

async function run(): Promise<void> {
  // 1. Blob basics
  const blob = new Blob(["hello ", "world"], { type: "TEXT/PLAIN" });
  console.log("blob:", blob.size, blob.type, await blob.text());
  if (blob.size !== 11 || blob.type !== "text/plain" || (await blob.text()) !== "hello world") {
    fail("Blob construction failed");
  }
  if ((await blob.slice(0, 5).text()) !== "hello") fail("Blob.slice failed");
  if ((await blob.arrayBuffer()).byteLength !== 11) fail("Blob.arrayBuffer failed");

  // 2. FormData mutation API
  const fd = new FormData();
  fd.append("a", "1");
  fd.append("a", "2");
  fd.append("doc", new Blob(["blob-bytes"], { type: "text/plain" }), "note.txt");
  console.log("formdata API:", fd.has("a"), fd.getAll("a").length, fd.get("a"), fd.keys().length);
  if (!fd.has("a") || fd.getAll("a").length !== 2 || fd.get("a") !== "1" || fd.keys().length !== 3) {
    fail("FormData append/get/getAll failed");
  }
  let forEachCount = 0;
  fd.forEach((_value: string | Blob, _key: string, _parent: FormData) => {
    forEachCount++;
  });
  if (forEachCount !== 3 || fd.entries().length !== 3 || fd.values().length !== 3) {
    fail("FormData iteration failed");
  }
  fd.set("a", "only");
  fd.delete("doc");
  if (fd.get("a") !== "only" || fd.has("doc")) fail("FormData set/delete failed");

  // 3. new FormData(form) from DOM controls + selected files
  const form = document.getElementById("f");
  const title = document.getElementById("title");
  const file = document.getElementById("file");
  if (form === null || title === null || file === null) fail("missing form controls");
  setFileDialogResult(["/virtual/alpha.txt", "/virtual/beta.md"]);
  file.click();
  if (file.files.length !== 2) fail("file selection failed");

  title.value = "edited-title";
  const fromForm = new FormData(form);
  console.log("from form:", fromForm.keys().length, fromForm.get("title"), fromForm.getAll("upload").length);
  if (fromForm.get("title") !== "edited-title" || fromForm.getAll("upload").length !== 2) {
    fail("new FormData(form) did not read live controls");
  }
  const firstFile = fromForm.getAll("upload")[0];
  if (!(firstFile instanceof Blob) || window.Blob !== Blob || window.FormData !== FormData) {
    fail("FormData file is not a Blob or window globals mismatch");
  }
  if (firstFile.name !== "alpha.txt" || (await firstFile.text()) !== "alpha content") {
    fail("FormData file content mismatch");
  }
  fromForm.append("extra", "added");

  // 4. fetch() body = FormData -> auto multipart content-type and uploaded bytes
  const uploaded = await fetch(BASE + "/upload", { method: "POST", body: fromForm });
  const echo = await uploaded.json() as UploadEcho;
  console.log("upload status:", uploaded.status, echo.contentType);
  if (uploaded.status !== 200 || !echo.contentType.startsWith("multipart/form-data; boundary=")) {
    fail("fetch FormData did not set multipart content-type");
  }
  for (const expected of ["title", "edited-title", 'filename="alpha.txt"', "alpha content", 'filename="beta.md"', "# beta", "extra", "added"]) {
    if (!echo.body.includes(expected)) fail("multipart body missing " + expected);
  }
  setFileDialogResult(null);

  // 5. AbortController: pre-aborted signal
  const pre = new AbortController();
  let events = 0;
  let onabortCalls = 0;
  pre.signal.addEventListener("abort", () => { events++; });
  pre.signal.onabort = () => { onabortCalls++; };
  pre.abort("stopped");
  if (!pre.signal.aborted || events !== 1 || onabortCalls !== 1) fail("abort event dispatch failed");
  try {
    pre.signal.throwIfAborted();
    fail("throwIfAborted did not throw");
  } catch (err) {
    console.log("throwIfAborted caught:", typeof err, err instanceof Error ? err.message : err);
    if (typeof err !== "string" || err !== "stopped") fail("throwIfAborted reason mismatch");
  }
  try {
    await fetch(BASE + "/hello", { signal: pre.signal });
    fail("pre-aborted fetch should reject");
  } catch (err) {
    if (!(err instanceof Error) || err.name !== "AbortError" || !isAbortError(err)) {
      fail("pre-aborted fetch reject is not AbortError");
    }
  }
  console.log("pre-aborted:", events, onabortCalls);

  // 6. AbortController: abort an in-flight request
  const live = new AbortController();
  const slow = fetch(BASE + "/slow", { signal: live.signal });
  setTimeout(() => { live.abort(); }, 40);
  try {
    await slow;
    fail("in-flight fetch should reject after abort");
  } catch (err) {
    if (!(err instanceof Error) || err.name !== "AbortError") fail("in-flight abort reject is not AbortError");
  }
  console.log("in-flight abort:", live.signal.aborted, live.signal.reason instanceof AbortError);

  // 7. AbortSignal.timeout and AbortSignal.abort
  const timedOut = fetch(BASE + "/slow", { signal: AbortSignal.timeout(60) });
  try {
    await timedOut;
    fail("timeout fetch should reject");
  } catch (err) {
    if (!isAbortError(err)) fail("timeout reject is not AbortError");
  }
  const staticAborted = AbortSignal.abort("static");
  if (!staticAborted.aborted || staticAborted.reason !== "static") fail("AbortSignal.abort failed");
  console.log("abort signal statics: OK");

  // 8. A live non-aborted signal must not interfere with a normal request
  const healthy = new AbortController();
  const ok = await fetch(BASE + "/hello", { signal: healthy.signal });
  if (ok.status !== 200 || (await ok.text()) !== "hello from http") fail("fetch with healthy signal failed");

  // 9. ArrayBuffer request body: direct fetch, Request, and Response.arrayBuffer() round-trip
  const ab = new ArrayBuffer(5);
  const abBytes = new Uint8Array(ab);
  abBytes[0] = 72; abBytes[1] = 101; abBytes[2] = 108; abBytes[3] = 108; abBytes[4] = 111;
  const echoed = await fetch(BASE + "/echo", { method: "POST", body: ab });
  const echoPayload = await echoed.json() as EchoPayload;
  if (echoed.status !== 200 || echoPayload.received !== "Hello") fail("fetch ArrayBuffer body failed");

  const reqBuf = new ArrayBuffer(3);
  const reqBytes = new Uint8Array(reqBuf);
  reqBytes[0] = 66; reqBytes[1] = 121; reqBytes[2] = 101;
  const req = new Request(BASE + "/echo", { method: "POST", body: reqBuf });
  const reqResp = await window.fetch(req);
  const reqPayload = await reqResp.json() as EchoPayload;
  if (reqPayload.received !== "Bye") fail("Request/Window.fetch ArrayBuffer body failed");

  const helloBuf = await (await fetch(BASE + "/hello")).arrayBuffer();
  const loop = await fetch(BASE + "/echo", { method: "POST", body: helloBuf });
  const loopPayload = await loop.json() as EchoPayload;
  if (loopPayload.received !== "hello from http") fail("Response.arrayBuffer() -> fetch body round-trip failed");
  console.log("ArrayBuffer body: OK");
  console.log("p2-fetch-abort-formdata-verify done");
}

const pumping = pump(12000);
run().then(() => {
  done = true;
}).catch((err: Error) => {
  pumpError = err;
  done = true;
  console.log("RUN FAILED:", err.message);
});
pumping.then(() => {
  if (pumpError !== null) throw pumpError;
  if (!done) throw new Error("verification did not finish before pump timeout");
});
