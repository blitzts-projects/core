/// <reference path="./blitz.d.ts" />
//! Standard Canvas 2D API showcase, rendered by Blitz into PNG.

import { document, init, BlitzElement } from "./dom.ts";
import { CanvasRenderingContext2D, ImageData } from "./canvas2d.ts";

const OUT_DIR = "/workspace/blitz-dashboards";

function makeCanvas(parent: BlitzElement, w: number, h: number, margin: string): BlitzElement {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  c.style.display = "block";
  c.style.margin = margin;
  c.style.border = "1px solid rgb(209,213,219)";
  c.style.borderRadius = "8px";
  c.style.backgroundColor = "rgb(255,255,255)";
  parent.appendChild(c);
  return c;
}

function label(parent: BlitzElement, text: string): void {
  const d = document.createElement("div");
  d.textContent = text;
  d.style.fontSize = "14px";
  d.style.fontWeight = "700";
  d.style.color = "rgb(17,24,39)";
  d.style.marginBottom = "10px";
  parent.appendChild(d);
}

function drawGeometry(ctx: CanvasRenderingContext2D): void {
  const g = ctx.createLinearGradient(0, 0, 600, 420);
  g.addColorStop(0, "#eff6ff");
  g.addColorStop(0.5, "#dbeafe");
  g.addColorStop(1, "#eef2ff");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, 600, 420);

  // Dashed grid
  ctx.strokeStyle = "rgba(37,99,235,0.18)";
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 6]);
  for (let x = 40; x < 600; x += 40) {
    ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, 420); ctx.stroke();
  }
  for (let y = 40; y < 420; y += 40) {
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(600, y); ctx.stroke();
  }
  ctx.setLineDash([]);

  // Rounded rectangle with radial gradient
  const rg = ctx.createRadialGradient(150, 110, 8, 150, 110, 95);
  rg.addColorStop(0, "#fbbf24");
  rg.addColorStop(1, "#ef4444");
  ctx.fillStyle = rg;
  ctx.beginPath();
  ctx.roundRect(45, 45, 210, 135, [18, 18, 18, 18]);
  ctx.fill();
  ctx.strokeStyle = "#b91c1c";
  ctx.lineWidth = 2;
  ctx.stroke();

  // Bezier + quadratic paths
  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.strokeStyle = "#2563eb";
  ctx.lineWidth = 6;
  ctx.beginPath();
  ctx.moveTo(300, 160);
  ctx.bezierCurveTo(340, 40, 460, 40, 500, 160);
  ctx.stroke();
  ctx.strokeStyle = "#7c3aed";
  ctx.lineWidth = 4;
  ctx.beginPath();
  ctx.moveTo(300, 190);
  ctx.quadraticCurveTo(400, 290, 500, 190);
  ctx.stroke();
  ctx.restore();

  // Rotated rounded rect with transform + globalAlpha + composite
  ctx.save();
  ctx.translate(150, 300);
  ctx.rotate(-0.28);
  ctx.globalAlpha = 0.82;
  ctx.globalCompositeOperation = "multiply";
  ctx.fillStyle = "#10b981";
  ctx.beginPath();
  ctx.roundRect(-70, -35, 140, 70, 14);
  ctx.fill();
  ctx.restore();
  console.log("transform:", ctx.getTransform().toString());

  // Clip to circle, draw conic gradient inside
  ctx.save();
  ctx.beginPath();
  ctx.arc(430, 305, 78, 0, Math.PI * 2);
  ctx.clip();
  const cg = ctx.createConicGradient(0, 430, 305);
  cg.addColorStop(0, "#ef4444");
  cg.addColorStop(0.33, "#22c55e");
  cg.addColorStop(0.66, "#3b82f6");
  cg.addColorStop(1, "#ef4444");
  ctx.fillStyle = cg;
  ctx.fillRect(340, 215, 180, 180);
  ctx.restore();
  ctx.strokeStyle = "#1e293b";
  ctx.lineWidth = 3;
  ctx.beginPath();
  ctx.ellipse(430, 305, 78, 78, 0, 0, Math.PI * 2);
  ctx.stroke();

  // arcTo + arc + clearRect
  ctx.strokeStyle = "#0f172a";
  ctx.lineWidth = 3;
  ctx.beginPath();
  ctx.moveTo(40, 380);
  ctx.arcTo(40, 405, 70, 405, 20);
  ctx.lineTo(235, 405);
  ctx.stroke();

  ctx.fillStyle = "#111827";
  ctx.beginPath();
  ctx.arc(270, 392, 14, 0, Math.PI * 2, false);
  ctx.fill();
  ctx.clearRect(290, 385, 20, 14);

  console.log("isPointInPath(circle):", ctx.isPointInPath(270, 392));
}

function drawText(ctx: CanvasRenderingContext2D): void {
  ctx.fillStyle = "#f8fafc";
  ctx.fillRect(0, 0, 520, 200);
  ctx.font = "bold 28px sans-serif";
  ctx.fillStyle = "#0f172a";
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.fillText("Canvas 2D Text", 20, 48);
  const m = ctx.measureText("Canvas 2D Text");
  console.log("measureText:", m.width, m.fontBoundingBoxAscent, m.fontBoundingBoxDescent);

  ctx.font = "16px sans-serif";
  ctx.fillStyle = "#2563eb";
  ctx.textAlign = "center";
  ctx.fillText("Centered", 260, 88);
  ctx.textAlign = "right";
  ctx.fillText("Right aligned", 500, 88);

  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.font = "bold 22px sans-serif";
  ctx.strokeStyle = "#7c3aed";
  ctx.lineWidth = 1.5;
  ctx.strokeText("Stroked outline", 20, 136);

  ctx.fillStyle = "#16a34a";
  ctx.font = "14px sans-serif";
  ctx.textBaseline = "top";
  ctx.fillText("Top baseline", 20, 156);
  ctx.textBaseline = "bottom";
  ctx.fillText("Bottom baseline", 260, 190);
}

function drawPixels(ctx: CanvasRenderingContext2D): void {
  // Offscreen source canvas
  const src = document.createElement("canvas");
  src.width = 80;
  src.height = 80;
  const sctx = src.getContext("2d")!;
  const sg = sctx.createLinearGradient(0, 0, 80, 80);
  sg.addColorStop(0, "#f97316");
  sg.addColorStop(1, "#db2777");
  sctx.fillStyle = sg;
  sctx.fillRect(0, 0, 80, 80);
  sctx.fillStyle = "rgba(255,255,255,0.9)";
  sctx.beginPath();
  sctx.arc(40, 40, 26, 0, Math.PI * 2);
  sctx.fill();

  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, 520, 200);
  ctx.drawImage(sctx, 20, 20, 120, 120);
  ctx.drawImage(sctx, 20, 20, 40, 40, 160, 20, 120, 120);

  // getImageData / putImageData: invert a rectangle
  const img = ctx.getImageData(160, 20, 120, 120);
  const inverted = new ImageData(img.width, img.height);
  for (let i = 0; i < img.data.length; i += 4) {
    inverted.data[i] = 255 - img.data[i];
    inverted.data[i + 1] = 255 - img.data[i + 1];
    inverted.data[i + 2] = 255 - img.data[i + 2];
    inverted.data[i + 3] = img.data[i + 3];
  }
  ctx.putImageData(inverted, 310, 20);
  console.log("pixel (160,20):", img.data[0], img.data[1], img.data[2], img.data[3]);
}

init({
  html: `<!doctype html><html><head><title>Canvas 2D</title></head><body style="margin:0;background:rgb(243,244,246);font-family:sans-serif"></body></html>`,
  width: 1200,
  height: 800,
});
document.title = "Canvas 2D | Northstar";

const root = document.createElement("div");
root.style.display = "flex";
root.style.width = "1200px";
root.style.height = "800px";
root.style.padding = "28px";
root.style.boxSizing = "border-box";
root.style.gap = "24px";

const left = document.createElement("div");
left.style.width = "620px";
label(left, "Paths · Gradients · Transforms · Clip");
drawGeometry(makeCanvas(left, 600, 420, "0").getContext("2d")!);
root.appendChild(left);

const right = document.createElement("div");
right.style.width = "520px";
label(right, "Text · measureText · fillText / strokeText");
drawText(makeCanvas(right, 520, 200, "0").getContext("2d")!);
label(right, "drawImage · getImageData / putImageData");
drawPixels(makeCanvas(right, 520, 200, "0").getContext("2d")!);
root.appendChild(right);

document.body!.appendChild(root);
document.resolve(0);
console.log("canvas.png bytes:", document.savePng(OUT_DIR + "/canvas.png"));
document.destroy();
