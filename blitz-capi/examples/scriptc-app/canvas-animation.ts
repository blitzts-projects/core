/// <reference path="./blitz.d.ts" />
//! requestAnimationFrame + Canvas 2D animation end-to-end check.
//!
//! Frame callbacks are dispatched by `document.resolve(now)` (the host frame
//! loop), so DOM/Canvas mutations from rAF are visible in the same frame.

import { init, performance, document, window } from "./dom.ts";
import { CanvasRenderingContext2D } from "./canvas2d.ts";

const W = 480;
const H = 300;
const FRAMES = 12;

init({ width: W, height: H });

const canvas = document.createElement("canvas");
canvas.setAttribute("width", W.toString());
canvas.setAttribute("height", H.toString());
canvas.style.position = "absolute";
canvas.style.left = "0px";
canvas.style.top = "0px";
document.body!.appendChild(canvas);
const ctx = canvas.getContext("2d") as CanvasRenderingContext2D;

const label = document.createElement("div");
label.style.position = "absolute";
label.style.left = "16px";
label.style.top = "12px";
label.style.fontSize = "16px";
label.style.fontWeight = "bold";
label.style.color = "#1e293b";
document.body!.appendChild(label);

let frameCount = 0;
let timestamps: number[] = [];
let cancelledRan = false;
let cancelledId = 0;

function drawFrame(now: number): void {
  frameCount++;
  timestamps.push(now);
  const t = (frameCount - 1) / (FRAMES - 1);

  ctx.fillStyle = "#f8fafc";
  ctx.fillRect(0, 0, W, H);

  ctx.fillStyle = "#e2e8f0";
  ctx.fillRect(40, 250, 400, 12);
  ctx.fillStyle = "#3b82f6";
  ctx.fillRect(40, 250, 400 * t, 12);

  const x = 60 + 360 * t;
  const y = 130 - Math.sin(t * Math.PI * 2) * 55;
  ctx.fillStyle = "rgba(59, 130, 246, 0.25)";
  ctx.beginPath();
  ctx.arc(x, y, 30, 0, Math.PI * 2);
  ctx.fill();
  ctx.fillStyle = "#2563eb";
  ctx.beginPath();
  ctx.arc(x, y, 18, 0, Math.PI * 2);
  ctx.fill();

  ctx.fillStyle = "#0f172a";
  ctx.font = "bold 18px sans-serif";
  ctx.fillText("frame " + frameCount, 40, 40);
  label.textContent = "rAF " + frameCount + " / " + FRAMES;

  // Re-register from inside a callback: must run on the NEXT frame, not re-enter.
  if (frameCount < FRAMES) {
    window.requestAnimationFrame(drawFrame);
  }
}

const clock0 = performance.now();
const first = window.requestAnimationFrame(drawFrame);
cancelledId = window.requestAnimationFrame(() => { cancelledRan = true; });
window.cancelAnimationFrame(cancelledId);

// Drive 12 frames with a deterministic 60fps clock.
let frameTime = 1000.0;
for (let i = 0; i < FRAMES; i++) {
  document.resolve(frameTime);
  const rendered = document.render(new Uint8Array(W * H * 4));
  if (rendered !== W * H * 4) throw new Error("render failed at frame " + i);
  frameTime += 1000.0 / 60.0;
}

const clock1 = performance.now();
console.log("first id:", first, "cancelled id:", cancelledId);
console.log("frameCount:", frameCount, "expected:", FRAMES);
console.log("cancelledRan:", cancelledRan);
console.log("first timestamp:", timestamps[0], "last timestamp:", timestamps[timestamps.length - 1]);
console.log("monotonic timestamps:", timestamps[FRAMES - 1] > timestamps[0]);
console.log("label:", label.textContent);
console.log("performance.now delta > 0:", clock1 > clock0);
console.log("png bytes:", document.savePng("/workspace/blitz-dashboards/animation.png"));
