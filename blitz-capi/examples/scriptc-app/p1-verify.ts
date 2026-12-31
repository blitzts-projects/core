/// <reference path="./blitz.d.ts" />
// End-to-end verification of P1 DOM APIs and dynamic stylesheets.

import { document, init, window } from "./dom.ts";
import { MutationObserver } from "./observers.ts";

init({
  html: `<!doctype html><html><head></head><body>
    <div id="app" class="panel" data-role="main">
      <span class="tag" data-role="pill">A</span>
      <p class="tag note">B</p>
      <button id="go" class="primary">Go</button>
    </div>
  </body></html>`,
  width: 800,
  height: 600,
});
const body = document.body;
const head = document.head;
const app = document.getElementById("app");
const go = document.getElementById("go");
if (body === null || head === null || app === null || go === null) throw new Error("missing nodes");
document.resolve();

// Interned identity across lookup paths
const go2 = document.querySelector("#go");
console.log("identity:", go === go2);

// matches / closest
const firstTag = document.querySelector(".tag");
if (firstTag === null) throw new Error("no tag");
console.log("matches:", firstTag.matches("span.tag[data-role=pill]"), firstTag.matches("div.tag"));
const c1 = firstTag.closest("#app");
const c2 = firstTag.closest(".panel");
console.log("closest:", c1 !== null ? c1.id : "none", c2 !== null ? c2.className : "none");

// querySelectorAll (compound, attribute, grouped, universal)
const tags = document.querySelectorAll(".tag");
console.log("tags:", tags.length, tags[0].textContent, tags[1].textContent);
const roles = document.querySelectorAll("[data-role]");
console.log("roles:", roles.length);
const grouped = document.querySelectorAll("button, p.note");
console.log("grouped:", grouped.length, grouped[0].tagName, grouped[1].tagName);
const star = body.querySelectorAll("*");
console.log("star:", star.length);
console.log("inApp:", app.querySelectorAll(".tag").length);
console.log("outerHTML:", go.outerHTML);

// Dynamic stylesheet injection through Stylo
const style = document.createElement("style");
style.textContent = "#go { background-color: rgb(7, 8, 9); }";
head.appendChild(style);
document.resolve();
console.log("dynamic style:", window.getComputedStyle(go).getPropertyValue("background-color"));

// innerHTML mutation + selector refresh
const mutLog: string[] = [];
const mo = new MutationObserver((records) => {
  for (let i = 0; i < records.length; i++) {
    mutLog.push(records[i].type + ":" + records[i].target.nodeName + ":" + records[i].attributeName);
  }
});
mo.observe(app, { childList: true, subtree: true, attributes: true });
app.innerHTML = "<span id='replaced'>R</span>";
window.runAnimationFrame();
console.log("mutations:", mutLog.join(" | "));
const replaced = document.getElementById("replaced");
console.log("replaced:", replaced !== null ? replaced.textContent : "none",
  "tags after:", app.querySelectorAll(".tag").length);
mo.disconnect();
console.log("p1-verify done");
