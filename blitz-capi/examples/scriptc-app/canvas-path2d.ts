/// <reference path="./blitz.d.ts" />
import { document, init } from "./dom.ts";
import { Path2D, DOMMatrix } from "./canvas2d.ts";

init({ html: `<!doctype html><html><head><title>p2d</title></head><body style="margin:0;background:rgb(255,255,255)"></body></html>`, width: 300, height: 200 });
const c = document.createElement("canvas");
c.width = 300; c.height = 200;
document.body!.appendChild(c);
const ctx = c.getContext("2d")!;
ctx.fillStyle = "#ffffff"; ctx.fillRect(0, 0, 300, 200);

// SVG path with lines, cubic, quadratic and elliptical arc
const p = new Path2D("M20,20 L120,20 C140,20 140,80 120,80 L20,80 Q10,50 20,20 Z");
console.log("in path:", ctx.isPointInPath(p, 60, 50), "outside:", ctx.isPointInPath(p, 200, 50));
ctx.fillStyle = "#2563eb";
ctx.fill(p);
ctx.strokeStyle = "#1e3a8a";
ctx.lineWidth = 3;
ctx.stroke(p);
console.log("in stroke:", ctx.isPointInStroke(p, 15, 50));

const circle = new Path2D("M180,50 A30,30 0 1,0 240,50 A30,30 0 1,0 180,50 Z");
ctx.fillStyle = "#dc2626";
ctx.fill(circle);
console.log("in arc:", ctx.isPointInPath(circle, 210, 50));

// addPath with transform
const combined = new Path2D();
combined.addPath(p, new DOMMatrix([1, 0, 0, 1, 0, 100]));
console.log("in combined:", ctx.isPointInPath(combined, 60, 150));
ctx.fillStyle = "#16a34a";
ctx.fill(combined);

// clip to Path2D
ctx.save();
ctx.clip(circle);
ctx.fillStyle = "#f59e0b";
ctx.fillRect(170, 10, 80, 80);
ctx.restore();

// evenodd compound path
const ring = new Path2D("M250,120 h40 v40 h-40 Z M260,130 h20 v20 h-20 Z");
console.log("evenodd hole:", ctx.isPointInPath(ring, 270, 140, "evenodd"), "evenodd wall:", ctx.isPointInPath(ring, 255, 140, "evenodd"));
ctx.fillStyle = "#7c3aed";
ctx.fill(ring, "evenodd");

document.resolve(0);
console.log("png bytes:", document.savePng("/workspace/blitz-dashboards/path2d.png"));
document.destroy();
