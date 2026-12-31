/// <reference path="./blitz.d.ts" />
// scriptc is the executable subject: `main` uses browser-style DOM APIs
// backed by Blitz's C ABI (linked via `--ffi ffi.json`).

import { document, window, init, BlitzElement } from "./dom.ts";

init({
  html: `<!doctype html>
<html>
  <head><title>scriptc + Blitz</title></head>
  <body style="background:white;margin:0"></body>
</html>`,
  width: 800,
  height: 600,
});

console.log("blitz ABI version:", blitzAbiVersion());
console.log("viewport:", window.innerWidth, "x", window.innerHeight);

// Vue/React-style DOM construction: createElement -> set props/style -> appendChild.
const app = document.createElement("div");
app.id = "app";
app.className = "root panel";
app.style.padding = "16px";
app.style.backgroundColor = "rgb(255,255,255)";
app.classList.add("active");

const heading = document.createElement("h1");
heading.id = "heading";
heading.textContent = "Hello from document.createElement";
app.appendChild(heading);

// List rendering (like v-for / .map).
const items = ["Alpha", "Beta", "Gamma"];
const list = document.createElement("ul");
for (let i = 0; i < items.length; i++) {
  const li = document.createElement("li");
  li.textContent = items[i];
  list.appendChild(li);
}
app.appendChild(list);

// A minimal reactive counter: state -> render(), driven by DOM events.
let count = 0;
const counter = document.createElement("div");
counter.id = "counter";
counter.className = "badge";
counter.style.width = "120px";
counter.style.height = "36px";
counter.style.backgroundColor = "rgb(230,230,230)";

function renderCounter(): void {
  counter.textContent = "count: " + count.toString();
  counter.setAttribute("data-count", count.toString());
}
renderCounter();

const button = document.createElement("div");
button.id = "btn";
button.setAttribute("role", "button");
button.className = "action primary";
button.style.width = "120px";
button.style.height = "36px";
button.style.backgroundColor = "rgb(210,230,255)";
button.style.marginTop = "8px";
button.textContent = "Click me";

button.addEventListener("click", (event) => {
  count += 1;
  renderCounter();
  heading.textContent = "Clicked " + count.toString() + " time(s)";
  heading.setAttribute("data-clicked", "true");
  app.classList.toggle("toggled");
  const targetId = event.target instanceof BlitzElement ? event.target.id : "";
  console.log(
    `[click] type=${event.type} target=${targetId} x=${event.clientX} y=${event.clientY}`,
  );
});

// DocumentFragment mounts a subtree in one go (like Vue's fragment patch).
const fragment = document.createDocumentFragment();
fragment.appendChild(counter);
fragment.appendChild(button);
app.appendChild(fragment);
document.body!.appendChild(app);

document.title = "scriptc drives Blitz";
document.resolve(0);

console.log("title:", document.title);
console.log("app class:", app.className, "classList:", app.classList.contains("active"));
console.log("button style.width:", button.style.width, "computed:", window.getComputedStyle(button).backgroundColor);
const rect = button.getBoundingClientRect();
console.log(`button rect: (${rect.x}, ${rect.y}) ${rect.width}x${rect.height}`);
console.log("same node handle:", document.getElementById("btn")!.handle === button.handle);
console.log("attached:", button.isConnected, "parent handle:", button.parentNode!.handle === app.handle);

// Event dispatch goes through Blitz's event queue -> DOM listener.
button.click();
document.resolve(16);

console.log("counter after click:", counter.textContent, "data-count:", counter.getAttribute("data-count"));
console.log("heading after click:", heading.textContent);
console.log("classList after toggle:", app.className);

// removeChild / insertBefore / replaceChild follow standard DOM semantics.
const note = document.createElement("span");
note.textContent = " inserted";
app.insertBefore(note, heading);
console.log("first child handle:", app.firstChild!.handle === note.handle, "text:", app.firstChild!.textContent);
app.removeChild(note);

const replacement = document.createElement("h2");
replacement.textContent = "Replaced heading";
app.replaceChild(replacement, heading);
console.log("after replace:", app.children.length, "children");

const pixels = new Uint8Array(800 * 600 * 4);
const rendered = document.render(pixels);
console.log("rendered RGBA bytes:", rendered);
if (rendered > 0) {
  let nonTransparent = 0;
  for (let i = 3; i < rendered; i += 4) {
    if (pixels[i] !== 0) nonTransparent++;
  }
  console.log("non-transparent pixels:", nonTransparent);
}

document.destroy();
console.log("done");
