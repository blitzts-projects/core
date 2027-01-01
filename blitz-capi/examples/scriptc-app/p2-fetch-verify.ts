/// <reference path="./blitz.d.ts" />
// End-to-end verification of real async fetch() against a local HTTP server.

import { fetch, init } from "./dom.ts";

init();

const BASE = "http://127.0.0.1:18765";

async function run(): Promise<void> {
  const r1 = await fetch(BASE + "/hello");
  console.log("GET:", r1.status, r1.ok, r1.headers.get("content-type"), await r1.text());

  const r2 = await fetch(BASE + "/echo", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: '{"a":1}',
  });
  console.log("POST:", r2.status, await r2.text());

  const r3 = await fetch(BASE + "/missing");
  console.log("404:", r3.status, r3.ok, r3.statusText);

  try {
    await fetch("http://127.0.0.1:1/unreachable");
    console.log("ERROR: expected rejection");
  } catch (err) {
    console.log("rejected:", err instanceof Error ? "Error" : "unknown");
  }

  const r5 = await fetch(BASE + "/echo", {
    method: "POST",
    headers: { "x-custom": "yes" },
    body: "injected",
  });
  console.log("POST custom header:", r5.status, await r5.text());

  console.log("p2-fetch-verify done");
}

run().then(() => {
  console.log("run resolved");
}).catch((err: Error) => {
  console.log("RUN FAILED:", err.message);
  throw err;
});
