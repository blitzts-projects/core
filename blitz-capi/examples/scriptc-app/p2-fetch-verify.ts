/// <reference path="./blitz.d.ts" />
// End-to-end verification of real async fetch() against a local HTTP server,
// plus the injected async network provider path.

import {
  fetch,
  init,
  setNetworkProvider,
  window,
} from "./dom.ts";

init();

const BASE = "http://127.0.0.1:18765";

let done = false;

async function pump(limitMs: number): Promise<void> {
  const end = performance.now() + limitMs;
  while (!done && performance.now() < end) {
    window.drainFetches();
    await new Promise<void>((resolve) => setTimeout(resolve, 5));
  }
}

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

  setNetworkProvider((doc: number, id: number, method: string, url: string, headersJson: string, body: Uint8Array) => {
    const encoded = new TextEncoder().encode("injected:" + method + ":" + url);
    blitzDocumentFetchComplete(doc, id, 202, '[["x-custom","yes"]]', encoded);
  });
  const r5 = await fetch("https://example.invalid/virtual", { method: "PUT" });
  console.log("provider:", r5.status, r5.headers.get("x-custom"), await r5.text());
  setNetworkProvider(null);

  console.log("p2-fetch-verify done");
}

const pumping = pump(8000);
run().then(() => {
  done = true;
  console.log("run resolved");
});
void pumping;
