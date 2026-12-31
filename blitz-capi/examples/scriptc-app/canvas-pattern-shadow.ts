/// <reference path="./blitz.d.ts" />
import { document, init } from "./dom.ts";
import { DOMMatrix } from "./canvas2d.ts";

init({ html: `<!doctype html><html><head><title>ps</title></head><body style="margin:0;background:rgb(255,255,255)"></body></html>`, width: 480, height: 260 });
const c = document.createElement("canvas");
c.width = 480; c.height = 260;
document.body!.appendChild(c);
const ctx = c.getContext("2d")!;
ctx.fillStyle = "#ffffff"; ctx.fillRect(0, 0, 480, 260);

// Build a 32x32 tile
const tile = document.createElement("canvas");
tile.width = 32; tile.height = 32;
const tctx = tile.getContext("2d")!;
tctx.fillStyle = "#fef3c7"; tctx.fillRect(0, 0, 32, 32);
tctx.fillStyle = "#f59e0b"; tctx.fillRect(0, 0, 16, 16);
tctx.fillStyle = "#1d4ed8"; tctx.beginPath(); tctx.arc(24, 24, 6, 0, Math.PI * 2); tctx.fill();

const pat = ctx.createPattern(tile, "repeat");
ctx.fillStyle = pat;
ctx.fillRect(20, 20, 180, 100);

const patX = ctx.createPattern(tile, "repeat-x");
ctx.fillStyle = patX;
ctx.fillRect(220, 20, 240, 32);

const patNo = ctx.createPattern(tile, "no-repeat");
patNo.setTransform(new DOMMatrix([2, 0, 0, 2, 220, 70]));
ctx.strokeStyle = patNo;
ctx.lineWidth = 12;
ctx.strokeRect(220, 70, 100, 50);

// Shadow (offset + blur)
ctx.save();
ctx.shadowColor = "rgba(15,23,42,0.55)";
ctx.shadowOffsetX = 8;
ctx.shadowOffsetY = 8;
ctx.shadowBlur = 10;
ctx.fillStyle = "#22c55e";
ctx.beginPath();
ctx.roundRect(20, 150, 120, 70, 12);
ctx.fill();
ctx.restore();

// Shadow on text and direction rtl
ctx.shadowColor = "rgba(220,38,38,0.5)";
ctx.shadowOffsetX = 3;
ctx.shadowOffsetY = 3;
ctx.font = "bold 24px sans-serif";
ctx.fillStyle = "#0f172a";
ctx.direction = "rtl";
ctx.textAlign = "start";
ctx.fillText("RTL start", 460, 190);
ctx.shadowColor = "rgba(0,0,0,0)";
ctx.shadowOffsetX = 0;
ctx.shadowOffsetY = 0;

document.resolve(0);
console.log("png bytes:", document.savePng("/workspace/blitz-dashboards/pattern-shadow.png"));
document.destroy();
