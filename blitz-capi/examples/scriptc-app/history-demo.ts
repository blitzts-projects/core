/// <reference path="./blitz.d.ts" />
//! Web-compatible `window.location` / `window.history` routing demo.
//!
//! `init({ url })` seeds the initial entry; `history.pushState` + `popstate`
//! drive a minimal client-side router without any C ABI changes.

import { document, window, init } from "./dom.ts";

interface Route {
  path: string;
  title: string;
  body: string;
}

const ROUTES: Route[] = [
  { path: "/", title: "Home", body: "Welcome to Blitz TS" },
  { path: "/about", title: "About", body: "History is backed by the document URL ABI" },
  { path: "/contact", title: "Contact", body: "hello@blitzts.dev" },
];

init({
  html: `<!doctype html><html><head><title>Blitz Router</title></head><body></body></html>`,
  url: "https://app.example.com/",
  width: 640,
  height: 400,
});

const root = document.createElement("div");
root.id = "app";
root.style.padding = "24px";
root.style.fontFamily = "sans-serif";
if (document.body !== null) document.body.appendChild(root);

const nav = document.createElement("nav");
nav.id = "nav";
root.appendChild(nav);

const view = document.createElement("main");
view.id = "view";
view.style.marginTop = "24px";
root.appendChild(view);

for (let i = 0; i < ROUTES.length; i++) {
  const route = ROUTES[i];
  const link = document.createElement("button");
  link.textContent = route.title;
  link.style.marginRight = "8px";
  link.addEventListener("click", () => {
    window.history.pushState({ path: route.path }, "", route.path);
    console.log("navigated:", window.location.href, "state:", window.location.pathname);
  });
  nav.appendChild(link);
}

function currentRoute(): Route {
  const path = window.location.pathname;
  for (let i = 0; i < ROUTES.length; i++) {
    if (ROUTES[i].path === path) return ROUTES[i];
  }
  return ROUTES[0];
}

function render(): void {
  const route = currentRoute();
  document.title = route.title;
  while (view.firstChild !== null) view.removeChild(view.firstChild);
  const heading = document.createElement("h1");
  heading.textContent = route.title;
  const paragraph = document.createElement("p");
  paragraph.textContent = route.body;
  view.appendChild(heading);
  view.appendChild(paragraph);
  console.log("render:", window.location.href, "title:", document.title);
}

window.addEventListener("popstate", render);
render();
console.log("history length:", window.history.length);
