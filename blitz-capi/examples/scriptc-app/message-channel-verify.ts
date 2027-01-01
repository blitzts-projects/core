/// <reference path="./blitz.d.ts" />
//! MessageChannel / MessagePort regression for the precompiled module.
//!
//! scriptc 0.6.1's runtime carries dynamic global constructors, but its
//! compiler frontend emits `scr_undef_global_read("MessageChannel")` for
//! `new MessageChannel()`. This verifies the statically compiled module
//! implementation (async delivery, `onmessage` + `addEventListener`, `once`,
//! `close`), that `window` exposes the same constructors, and that `globals.ts`
//! installs them for unmodified third-party code.

import "./globals.ts";
import { init, window as blitzWindow } from "./dom.ts";
import {
  BlitzMessageChannel as MessageChannel,
  BlitzMessagePort as MessagePort,
  type MessageListener,
} from "./message-channel.ts";

function assert(cond: boolean, message: string): void {
  if (!cond) throw new Error(message);
}

init({
  html: `<!doctype html><html><body><div id="out">ready</div></body></html>`,
  width: 400,
  height: 300,
});

function settle(): Promise<void> {
  return new Promise<void>((resolve) => setTimeout(resolve, 0));
}

// 1. Built-in globals exist and window exposes the same constructors.
assert(typeof MessageChannel === "function", "global MessageChannel");
assert(typeof MessagePort === "function", "global MessagePort");
assert((blitzWindow.MessageChannel as unknown) === (MessageChannel as unknown), "window.MessageChannel");
assert((blitzWindow.MessagePort as unknown) === (MessagePort as unknown), "window.MessagePort");

// 2. port1.postMessage -> peer onmessage, delivered asynchronously.
const ch = new MessageChannel();
let received: unknown = null;
let receivedType = "";
let receivedTargetOk = false;
const onPortMessage: MessageListener = (event) => {
  received = event.data;
  receivedType = event.type;
  receivedTargetOk = event.target === ch.port2;
};
ch.port2.onmessage = onPortMessage;
ch.port1.postMessage({ a: 1 });
assert(received === null, "postMessage must deliver asynchronously");
await settle();
assert(receivedType === "message", "message event type");
assert(received !== null, "onmessage delivered");
assert((received as { a: number }).a === 1, "onmessage payload");
assert(receivedTargetOk, "message event target is receiving port");

// 3. addEventListener("message") path and removeEventListener.
let listenerCount = 0;
const onMsg = (): void => { listenerCount++; };
ch.port2.addEventListener("message", onMsg);
ch.port1.postMessage("second");
await settle();
assert(listenerCount === 1, "addEventListener delivered");
ch.port2.removeEventListener("message", onMsg);
ch.port1.postMessage("third");
await settle();
assert(listenerCount === 1, "removeEventListener stops delivery");

// 4. once option.
let onceCount = 0;
ch.port2.addEventListener("message", () => { onceCount++; }, { once: true });
ch.port1.postMessage("a");
ch.port1.postMessage("b");
await settle();
assert(onceCount === 1, "once listener fires exactly once");

// 5. close() stops delivery on that port.
const closedChannel = new MessageChannel();
let closedHits = 0;
closedChannel.port2.onmessage = () => { closedHits++; };
closedChannel.port2.close();
closedChannel.port1.postMessage("ignored");
await settle();
assert(closedHits === 0, "closed port must not receive messages");

// 6. Both directions work (port2 -> port1).
let back: unknown = null;
const onReply: MessageListener = (event) => { back = event.data; };
ch.port1.onmessage = onReply;
ch.port2.postMessage("reply");
await settle();
assert(back === "reply", "reverse direction delivery");

// Open MessagePorts keep the runtime event loop alive (like Node).
ch.port1.close();
ch.port2.close();
closedChannel.port1.close();
closedChannel.port2.close();

console.log("MessageChannel verify passed");
