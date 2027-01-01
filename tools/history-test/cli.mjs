/**
 * Behavioural tests for the Web-compatible Location / History layer.
 *
 * Loads `history.ts` with Node's native TypeScript type stripping and a stub
 * `blitzDocumentSetBaseUrl`, so the exact shipped source is exercised without
 * requiring a Rust build or `scriptc`.
 */
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { stripTypeScriptTypes } from "node:module";
import { pathToFileURL } from "node:url";

const ROOT = path.resolve(import.meta.dirname, "../..");
const SOURCE = path.join(ROOT, "blitz-capi/examples/scriptc-app/history.ts");

const abiCalls = new Map();
globalThis.blitzDocumentSetBaseUrl = (doc, url) => {
  abiCalls.set(doc, url);
};

const raw = fs.readFileSync(SOURCE, "utf8").replace(/^\/\/\/ <reference path=.*\n/m, "");
const js = stripTypeScriptTypes(raw, { mode: "strip" });
const mod = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));
const { parseUrl, createNavigation, clearHistoryStates } = mod;

let passed = 0;
function test(name, fn) {
  fn();
  passed++;
  console.log("PASS", name);
}

test("parseUrl: absolute URL components", () => {
  const u = parseUrl("https://user:pass@example.com:8443/a/b/../c?x=1#top");
  assert.equal(u.protocol, "https:");
  assert.equal(u.username, "user");
  assert.equal(u.password, "pass");
  assert.equal(u.hostname, "example.com");
  assert.equal(u.port, "8443");
  assert.equal(u.host, "example.com:8443");
  assert.equal(u.origin, "https://example.com:8443");
  assert.equal(u.pathname, "/a/c");
  assert.equal(u.search, "?x=1");
  assert.equal(u.hash, "#top");
  assert.equal(u.href, "https://user:pass@example.com:8443/a/c?x=1#top");
});

test("parseUrl: relative, protocol-relative and opaque URLs", () => {
  const base = "https://example.com/app/index.html?q=1";
  assert.equal(parseUrl("../styles/main.css", base).href, "https://example.com/styles/main.css");
  assert.equal(parseUrl("?page=2", base).href, "https://example.com/app/index.html?page=2");
  assert.equal(parseUrl("#section", base).href, "https://example.com/app/index.html?q=1#section");
  assert.equal(parseUrl("//cdn.example.com/lib.js", base).href, "https://cdn.example.com/lib.js");
  assert.equal(parseUrl("about:blank", base).origin, "null");
  assert.equal(parseUrl("about:blank", base).pathname, "blank");
  assert.equal(parseUrl("data:text/plain,hi", base).protocol, "data:");
  assert.equal(parseUrl("/a", "about:blank").href, "http://localhost/a");
});

test("parseUrl: IPv6 and trailing slash", () => {
  const u = parseUrl("http://[::1]:3000/a/b/");
  assert.equal(u.hostname, "[::1]");
  assert.equal(u.port, "3000");
  assert.equal(u.origin, "http://[::1]:3000");
  assert.equal(u.pathname, "/a/b/");
});

test("navigation: initial URL synced to C ABI", () => {
  clearHistoryStates();
  const events = [];
  const nav = createNavigation(1, "https://app.example.com/", (e) => events.push(e));
  assert.equal(nav.location.href, "https://app.example.com/");
  assert.equal(nav.location.origin, "https://app.example.com");
  assert.equal(nav.history.length, 1);
  assert.equal(nav.history.state, null);
  assert.equal(abiCalls.get(1), "https://app.example.com/");
  assert.equal(events.length, 0);
});

test("history.pushState / replaceState: state, URL, ABI sync, no events", () => {
  const events = [];
  const nav = createNavigation(2, "https://app.example.com/", (e) => events.push(e));
  nav.history.pushState({ idx: 1 }, "", "/users?tab=all");
  assert.equal(nav.location.pathname, "/users");
  assert.equal(nav.location.search, "?tab=all");
  assert.equal(nav.history.state.idx, 1);
  assert.equal(nav.history.length, 2);
  assert.equal(abiCalls.get(2), "https://app.example.com/users?tab=all");
  assert.equal(events.length, 0);

  nav.history.replaceState({ idx: 1, key: "abc" }, "", "/users/42");
  assert.equal(nav.location.pathname, "/users/42");
  assert.equal(nav.history.state.key, "abc");
  assert.equal(nav.history.length, 2);
  assert.equal(abiCalls.get(2), "https://app.example.com/users/42");

  assert.throws(
    () => nav.history.pushState({}, "", "https://other.example.com/"),
    /SecurityError/,
  );
});

test("history.back / forward / go: popstate + hashchange", () => {
  const events = [];
  const nav = createNavigation(3, "https://app.example.com/", (e) => events.push(e));
  nav.history.pushState({ page: "home" }, "", "/home");
  nav.history.pushState({ page: "detail" }, "", "/detail#top");
  events.length = 0;

  nav.history.back();
  assert.equal(nav.location.pathname, "/home");
  assert.equal(nav.history.state.page, "home");
  assert.equal(abiCalls.get(3), "https://app.example.com/home");
  // Hash changed (#top -> ""), so both popstate and hashchange are dispatched.
  assert.equal(events.length, 2);
  assert.equal(events[0].type, "popstate");
  assert.equal(events[0].state.page, "home");
  assert.equal(events[0].oldURL, "https://app.example.com/detail#top");
  assert.equal(events[0].newURL, "https://app.example.com/home");
  assert.equal(events[1].type, "hashchange");

  nav.history.forward();
  assert.equal(events.length, 4);
  assert.equal(events[2].type, "popstate");
  assert.equal(events[2].state.page, "detail");
  assert.equal(events[3].type, "hashchange");
  assert.equal(events[3].oldURL, "https://app.example.com/home");
  assert.equal(events[3].newURL, "https://app.example.com/detail#top");

  nav.history.go(-2);
  assert.equal(nav.location.pathname, "/");
  assert.equal(nav.history.state, null);
  nav.history.go(99);
  assert.equal(nav.location.pathname, "/");
});

test("pushState truncates forward entries", () => {
  const nav = createNavigation(4, "https://app.example.com/", () => {});
  nav.history.pushState({ n: 1 }, "", "/1");
  nav.history.pushState({ n: 2 }, "", "/2");
  nav.history.back();
  nav.history.pushState({ n: 3 }, "", "/3");
  assert.equal(nav.history.length, 3);
  assert.equal(nav.location.pathname, "/3");
  nav.history.forward();
  assert.equal(nav.location.pathname, "/3");
});

test("location assign / replace / href / hash / search / reload", () => {
  const events = [];
  const nav = createNavigation(5, "https://app.example.com/", (e) => events.push(e));
  nav.location.assign("/a");
  assert.equal(nav.location.href, "https://app.example.com/a");
  assert.equal(nav.history.length, 2);
  assert.ok(events.some((e) => e.type === "popstate"));

  events.length = 0;
  nav.location.replace("/b");
  assert.equal(nav.location.pathname, "/b");
  assert.equal(nav.history.length, 2);

  events.length = 0;
  nav.location.hash = "#settings";
  assert.equal(nav.location.hash, "#settings");
  assert.equal(events.length, 1);
  assert.equal(events[0].type, "hashchange");

  events.length = 0;
  nav.location.search = "page=3";
  assert.equal(nav.location.search, "?page=3");
  assert.ok(events.some((e) => e.type === "popstate"));

  events.length = 0;
  nav.location.reload();
  assert.equal(events.length, 1);
  assert.equal(events[0].type, "popstate");
  assert.equal(events[0].newURL, nav.location.href);

  nav.location.pathname = "/x/../y";
  assert.equal(nav.location.pathname, "/y");
  assert.equal(nav.location.toString(), "https://app.example.com/y?page=3#settings");
});

test("multiple documents keep isolated history states", () => {
  const a = createNavigation(10, "https://app.example.com/a", () => {});
  const b = createNavigation(11, "https://app.example.com/b", () => {});
  a.history.pushState({ who: "a" }, "", "/a2");
  assert.equal(a.location.pathname, "/a2");
  assert.equal(b.location.pathname, "/b");
  assert.equal(abiCalls.get(10), "https://app.example.com/a2");
  assert.equal(abiCalls.get(11), "https://app.example.com/b");
});

async function testDomIntegration() {
  const srcDir = path.join(ROOT, "blitz-capi/examples/scriptc-app");
  const abiText = fs.readFileSync(path.join(srcDir, "blitz.d.ts"), "utf8");
  let nextHandle = 1;
  const baseUrls = new Map();
  for (const m of abiText.matchAll(/^declare function (\w+)/gm)) {
    globalThis[m[1]] = () => 0;
  }
  globalThis.blitzEngineCreate = () => nextHandle++;
  globalThis.blitzDocumentFromHtml = () => nextHandle++;
  globalThis.blitzDocumentViewport = () => true;
  globalThis.blitzDocumentSetBaseUrl = (doc, url) => baseUrls.set(doc, url);

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "blitzts-history-test-"));
  try {
    for (const name of ["dom.ts", "shadow-dom.ts", "selector.ts", "canvas2d.ts", "history.ts", "mutations.ts", "layout-hub.ts", "observers.ts", "abort.ts", "blob.ts", "files.ts", "form-data.ts", "fetch.ts", "fetch-native.ts", "dataset.ts", "event-base.ts", "events.ts", "storage.ts", "navigator.ts", "css-utils.ts", "file-reader.ts"]) {
      const text = fs.readFileSync(path.join(srcDir, name), "utf8")
        .replace(/^\/\/\/ <reference path=.*\n/m, "")
        .replaceAll('"./dom.ts"', '"./dom.mjs"')
        .replaceAll('"./shadow-dom.ts"', '"./shadow-dom.mjs"')
        .replaceAll('"./selector.ts"', '"./selector.mjs"')
        .replaceAll('"./canvas2d.ts"', '"./canvas2d.mjs"')
        .replaceAll('"./history.ts"', '"./history.mjs"')
        .replaceAll('"./mutations.ts"', '"./mutations.mjs"')
        .replaceAll('"./layout-hub.ts"', '"./layout-hub.mjs"')
        .replaceAll('"./observers.ts"', '"./observers.mjs"')
        .replaceAll('"./abort.ts"', '"./abort.mjs"')
        .replaceAll('"./blob.ts"', '"./blob.mjs"')
        .replaceAll('"./files.ts"', '"./files.mjs"')
        .replaceAll('"./form-data.ts"', '"./form-data.mjs"')
        .replaceAll('"./fetch.ts"', '"./fetch.mjs"')
        .replaceAll('"./fetch-native.ts"', '"./fetch-native.mjs"')
        .replaceAll('"./dataset.ts"', '"./dataset.mjs"')
        .replaceAll('"./event-base.ts"', '"./event-base.mjs"')
        .replaceAll('"./events.ts"', '"./events.mjs"')
        .replaceAll('"./storage.ts"', '"./storage.mjs"')
        .replaceAll('"./navigator.ts"', '"./navigator.mjs"')
        .replaceAll('"./css-utils.ts"', '"./css-utils.mjs"')
        .replaceAll('"./file-reader.ts"', '"./file-reader.mjs"');
      fs.writeFileSync(path.join(tmp, name.replace(/\.ts$/, ".mjs")), stripTypeScriptTypes(text, { mode: "strip" }));
    }
    const dom = await import(pathToFileURL(path.join(tmp, "dom.mjs")).href);
    const doc = dom.init({ url: "https://app.example.com/start" });
    assert.equal(dom.window.location, dom.document.location);
    assert.equal(dom.document.URL, "https://app.example.com/start");
    assert.equal(dom.document.baseURI, "https://app.example.com/start");
    assert.equal(baseUrls.get(doc.handle), "https://app.example.com/start");

    const events = [];
    const listener = (event) => events.push(event);
    dom.window.addEventListener("popstate", listener);
    dom.window.history.pushState({ route: "users" }, "", "/users");
    assert.equal(events.length, 0);
    assert.equal(dom.window.location.pathname, "/users");
    assert.equal(dom.window.history.state.route, "users");
    assert.equal(baseUrls.get(doc.handle), "https://app.example.com/users");

    dom.window.history.back();
    assert.equal(events.length, 1);
    assert.equal(events[0].type, "popstate");
    assert.equal(events[0].state, null);
    assert.equal(events[0].oldURL, "https://app.example.com/users");
    assert.equal(events[0].newURL, "https://app.example.com/start");

    dom.window.removeEventListener("popstate", listener);
    dom.window.history.forward();
    assert.equal(events.length, 1);

    const reset = dom.init({ url: "https://app.example.com/reset" });
    assert.equal(dom.window.location.href, "https://app.example.com/reset");
    assert.equal(dom.window.history.length, 1);
    assert.equal(baseUrls.get(reset.handle), "https://app.example.com/reset");
    console.log("PASS dom.ts integration: window.location / history / popstate / init({ url })");
    passed++;
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

await testDomIntegration();
console.log(`\n${passed} tests passed`);
