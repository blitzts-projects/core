/// <reference path="./blitz.d.ts" />
import { document, init } from "./dom.ts";
import { CanvasRenderingContext2D } from "./canvas2d.ts";
init({
  html: `<!doctype html><html><head><title>canvas</title></head><body style="margin:0;background:rgb(255,255,255)"></body></html>`,
  width: 400, height: 300,
});
const c = document.createElement("canvas");
c.width = 300;
c.height = 200;
c.style.display = "block";
document.body!.appendChild(c);
const ctx = c.getContext("2d")!;
ctx.fillStyle = "#2563eb";
ctx.fillRect(0, 0, 300, 200);
ctx.fillStyle = "rgba(255,255,255,0.9)";
ctx.beginPath();
ctx.arc(100, 100, 60, 0, Math.PI * 2);
ctx.fill();
ctx.font = "bold 24px sans-serif";
ctx.fillStyle = "#111827";
ctx.fillText("Hello", 140, 110);
document.resolve(0);
console.log("png bytes:", document.savePng("/tmp/blitz-dashboards/canvas-smoke.png"));
console.log("ctx:", ctx instanceof CanvasRenderingContext2D, "measure:", ctx.measureText("Hello").width);
document.destroy();
