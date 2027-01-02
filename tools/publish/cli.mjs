#!/usr/bin/env node
/**
 * Publish CLI for the `@blitzts/dom` native TypeScript package.
 *
 * Ships the browser-style DOM / Canvas 2D / rAF layer over Blitz's C ABI as
 * uncompiled strict `.ts` sources (0 JS, 0 `any`, 0 `__DEV__`) plus the matching
 * `blitz-abi.ts` global declarations and an `ffi.json` template.
 *
 * `"scriptc": { "source": true }` opts the package into scriptc's source-package
 * mode, so files installed under `node_modules` are compiled as program sources.
 *
 * Usage:
 *   node tools/publish/cli.mjs
 *   node tools/publish/cli.mjs --pack
 *   node tools/publish/cli.mjs --scope @blitzts --version 0.1.2 --publish --yes
 */
import fs from "node:fs";
import path from "node:path";
import { npmPublish, normalizeScope, parsePublishArgs } from "./npm-utils.mjs";

const ROOT = path.resolve(import.meta.dirname, "../..");
const SRC = path.join(ROOT, "blitz-capi/examples/scriptc-app");
const OUT = path.join(ROOT, "dist/npm/dom");
const SOURCE_FILES = ["dom.ts", "globals.ts", "shadow-dom.ts", "selector.ts", "canvas2d.ts", "history.ts", "mutations.ts", "layout-hub.ts", "observers.ts", "abort.ts", "blob.ts", "files.ts", "form-data.ts", "fetch.ts", "fetch-native.ts", "dataset.ts", "message-channel.ts", "event-base.ts", "events.ts", "storage.ts", "navigator.ts", "css-utils.ts", "file-reader.ts", "plural-rules.ts"];
const REFERENCE_LINE = '/// <reference path="./blitz.d.ts" />\n';
const IMPORT_RE = /(\bfrom\s*|\bimport\s*|\bimport\s*\()(["'])([^"']+)\2/g;
const CAPI_PLATFORMS = ["linux-x64", "darwin-arm64", "darwin-x64", "win32-x64"];

function parseArgs(argv) {
  return parsePublishArgs(argv, {
    version: "0.3.0",
  });
}

function readmeFor(pkgName, version, capiPkgName, bindingCount) {
  return `# ${pkgName}

Browser-style DOM, Canvas 2D and \`requestAnimationFrame\` layer over the
[Blitz](https://github.com/DioxusLabs/blitz) C ABI, for
[\`scriptc\`](https://github.com/vercel-labs/scriptc) AOT compilation.

Ships **uncompiled strict \`.ts\` sources only** — no JavaScript build output,
no \`any\`, no \`__DEV__\`. Objects are lightweight handles over C handles; no
second DOM tree is kept on the scriptc side.

\`\`\`bash
npm install ${pkgName}@${version}
\`\`\`

\`\`\`ts
import { init, document, requestAnimationFrame } from '${pkgName}';
import { CanvasRenderingContext2D } from '${pkgName}/canvas2d';
\`\`\`

The package declares \`"scriptc": { "source": true }\`, so scriptc compiles its
\`.ts\` sources from \`node_modules\` as part of your program. C ABI globals are
provided by \`./blitz-abi.ts\` (imported from \`./index.ts\`), avoiding \`.d.ts\`
declaration merging issues under \`--ffi\`.

## Author CSS

Pass \`css\` to \`init({ html, css })\` to inject an author \`<style>\` element. Blitz's
Stylo cascade resolves selectors (including \`+\` / \`~\` / descendant), \`:hover\` /
\`:active\` / \`:focus\`, \`!important\`, specificity and \`@media\`. Precompile your
\`.css\` locally into a static TS string constant (\`tools/css-compile/cli.mjs\` in
this repository) and pass it as \`css\` — the string is compiled into the binary
with no runtime file IO.

## Linking the native library

The package includes \`ffi.json\` with all C ABI bindings (${bindingCount} functions) and
system libraries; \`libraries\` is intentionally empty because the Blitz native
library is platform-specific. npm installs the matching optional dependency
(\`${capiPkgName}@latest\` and its darwin-arm64 / darwin-x64 / win32-x64
siblings: \`.so\`, \`.dylib\`, \`.dll\`), and \`vite-native-codemod\` resolves it automatically into
\`.native/ffi.json\` during \`--build\`.

To link manually, point \`libraries\` at the installed shared library:

\`\`\`json
{
  "libraries": ["node_modules/${capiPkgName}/libblitz_capi.so"]
}
\`\`\`

\`\`\`bash
scriptc build main.ts --ffi ffi.json -o app
\`\`\`

For an unsupported platform, build the library from this repository and pass
\`--ffi <path>\`.

## Web globals without per-file imports

\`ffi.json\` can only export functions, so it cannot inject object globals like
\`window.document\` or \`window.localStorage\`. Import \`${pkgName}/globals\` as the
first statement of your native entry (the Vite-native codemod does this
automatically): it installs the standard Web globals on \`globalThis\` once, and
\`init()\` refreshes them whenever the active document changes. Every module —
including unmodified third-party TS libraries — can then use \`window\`,
\`document\`, \`location\`, \`history\`, \`localStorage\` and the DOM constructors
directly.

\`\`\`ts
import '${pkgName}/globals';
import { init } from '${pkgName}';
\`\`\`

## Custom Elements and Shadow DOM style scoping

\`customElements.define\` / \`get\` / \`whenDefined\` / \`upgrade\` and \`class MyEl extends HTMLElement\` work with no C ABI changes: parsed HTML is upgraded after \`init()\`, \`document.createElement\` hits the registry, and \`connectedCallback\`, \`disconnectedCallback\`, \`attributeChangedCallback\` (with \`static observedAttributes\`) fire on DOM mutations.

\`attachShadow({ mode })\` provides ShadyCSS-style style encapsulation in the TS layer: every shadow-subtree element is tagged with \`data-bz-scope="<scope>"\` (a dedicated attribute, never a className prefix, so \`className\` / \`classList\` cannot strip it); document CSS is rewritten to \`:not([data-bz-scope])\` so global rules cannot leak in; and shadow \`<style>\` rules are scoped with \`[data-bz-scope]\` and injected through Blitz's native \`<style>\` support so they cannot leak out. \`:host\`, \`:host(...)\`, \`:host-context(...)\`, \`::slotted(...)\`, combinators, pseudo-classes (\`:hover\`), \`@media\` and \`@keyframes\` are handled; one stylesheet is injected per component tag.

\`\`\`ts
class MyCounter extends HTMLElement {
  static observedAttributes = ['count'];
  connectedCallback() {
    const root = this.attachShadow({ mode: 'open' });
    root.innerHTML = '<style>:host { display: block; } p { color: blue; }</style><p>COUNT=' + (this.getAttribute('count') ?? '0') + '</p>';
  }
  attributeChangedCallback() { this.render(); }
  render() { this.textContent = 'COUNT=' + (this.getAttribute('count') ?? '0'); }
}
customElements.define('my-counter', MyCounter);
\`\`\`

Boundaries: this is a Light DOM approximation of Shadow DOM, not a separate shadow tree. \`<slot>\` node projection / event retargeting, \`adoptedStyleSheets\`, \`::part\` / \`::theme\` and \`ElementInternals\` are not implemented; inheritable CSS properties still inherit from the host as in native Shadow DOM.

Exports: \`.\` (\`./index.ts\`), \`./globals\`, \`./dom\`, \`./shadow-dom\`, \`./canvas2d\`, \`./observers\`, \`./blitz-abi.ts\`, \`./ffi.json\`.
Generated by \`node tools/publish/cli.mjs\`.
`;
}

function verify(dir, pkgJson) {
  const errors = [];
  const anyRe = /:\s*any\b|<any>|as any\b|Array<any>|any\[\]/;
  const files = [];
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.isFile()) files.push(e.name);
  }
  const tsFiles = files.filter((f) => f.endsWith(".ts") || f.endsWith(".d.ts"));
  for (const name of tsFiles) {
    const text = fs.readFileSync(path.join(dir, name), "utf8");
    if (anyRe.test(text)) errors.push(`${name}: contains \`any\``);
    if (text.includes("__DEV__")) errors.push(`${name}: contains \`__DEV__\``);
    for (const m of text.matchAll(IMPORT_RE)) {
      const spec = m[3];
      if (!spec.startsWith(".")) continue;
      if (!fs.existsSync(path.resolve(dir, spec))) errors.push(`${name}: unresolved import '${spec}'`);
    }
  }
  if (files.some((f) => f.endsWith(".js"))) errors.push("package contains .js files");
  if (files.some((f) => f.endsWith(".d.ts"))) errors.push("package contains .d.ts files (use blitz-abi.ts instead)");
  if (pkgJson.scriptc?.source !== true) errors.push("package.json: missing \"scriptc\": { \"source\": true }");
  if (!pkgJson.optionalDependencies || Object.keys(pkgJson.optionalDependencies).length === 0)
    errors.push("package.json: missing optionalDependencies for platform native library");
  const abiPath = path.join(dir, "blitz-abi.ts");
  if (!fs.existsSync(abiPath)) errors.push("missing blitz-abi.ts");
  else {
    const abi = fs.readFileSync(abiPath, "utf8");
    if (!abi.includes("declare global {")) errors.push("blitz-abi.ts: missing `declare global`");
    if (/^declare function\b/m.test(abi)) errors.push("blitz-abi.ts: `declare function` triggers SC5003 under --ffi");
  }
  for (const name of tsFiles) {
    if (fs.readFileSync(path.join(dir, name), "utf8").includes("/// <reference path="))
      errors.push(`${name}: stale /// <reference path= directive`);
  }
  const ffi = JSON.parse(fs.readFileSync(path.join(dir, "ffi.json"), "utf8"));
  if (!Array.isArray(ffi.functions) || ffi.functions.length === 0) errors.push("ffi.json: missing functions");
  if (!Array.isArray(ffi.libraries)) errors.push("ffi.json: missing libraries array");
  for (const [key, value] of Object.entries(pkgJson.exports)) {
    if (key === "./package.json") continue;
    if (typeof value === "string" && !fs.existsSync(path.join(dir, value))) errors.push(`exports.${key}: missing ${value}`);
  }
  if (!fs.existsSync(path.join(dir, pkgJson.main))) errors.push(`main: missing ${pkgJson.main}`);
  return { errors, fileCount: tsFiles.length, jsCount: files.filter((f) => f.endsWith(".js")).length };
}

function makeAbiTs() {
  // Generate the signature-only C ABI from ffi.json so every manifest function
  // is bound, plus `blitz_*_callback` types (which scriptc does not inject) and
  // any hand-written fetch bindings absent from ffi.json.
  const raw = fs.readFileSync(path.join(SRC, "blitz.d.ts"), "utf8");
  const rawLines = raw.split("\n");
  const callbacks = rawLines.filter((l) => /^type blitz_\w+_callback\s*=/.test(l));
  const ffi = JSON.parse(fs.readFileSync(path.join(SRC, "ffi.json"), "utf8"));
  const prim = {
    u32: "number", i32: "number", u8: "number", bool: "boolean",
    f32: "number", f64: "number", string: "string",
    bytes: "Uint8Array", "mutable-bytes": "Uint8Array"
  };
  const tsType = (t) => (t === "void" ? "void" : (prim[t] ?? "number"));
  const paramType = (p) => {
    if (typeof p === "string") return prim[p] ?? "number";
    if (p.callback) return `blitz_${p.callback.id}_callback`;
    return "number";
  };
  const decl = ffi.functions.map((f) => {
    const params = f.params
      .filter((p) => !(p && typeof p === "object" && "context" in p))
      .map((p, i) => `arg${i}: ${paramType(p)}`);
    return `function ${f.name}(${params.join(", ")}): ${tsType(f.returns)};`;
  });
  const fromFfi = new Set(ffi.functions.map((f) => f.name));
  const extra = rawLines
    .filter((l) => /^declare function (blitz\w+)\(/.test(l))
    .filter((l) => !fromFfi.has(l.match(/^declare function (blitz\w+)/)[1]))
    .map((l) => l.replace(/^declare function /, "function"));
  // Fetch ABI is provided by libblitz_capi but not listed in ffi.json.
  const fetchAbi = [
    "type blitz_fetch_response_callback = (arg0: number, arg1: number, arg2: number, arg3: string, arg4: Uint8Array) => void;",
    "function blitzSetFetchResponseCallback(a: number, callback: blitz_fetch_response_callback): void;",
    "function blitzDocumentFetchStart(a: number, b: string, c: string, d: string, e: Uint8Array): number;",
    "function blitzDocumentFetchAbort(a: number, b: number): void;",
    "function blitzDocumentDrainFetches(a: number): number;"
  ];
  return `export {};\ndeclare global {\n${[...callbacks, ...decl, ...extra, ...fetchAbi].join("\n")}\n}\n`;
}

function main() {
  const args = parseArgs(process.argv);
  const scope = normalizeScope(args.scope);
  const pkgName = scope ? `${scope}/dom` : "dom";
  const capiPkgName = scope ? `${scope}/blitz-capi-linux-x64` : "blitz-capi-linux-x64";
  fs.rmSync(OUT, { recursive: true, force: true });
  fs.mkdirSync(OUT, { recursive: true });
  for (const name of SOURCE_FILES) {
    let text = fs.readFileSync(path.join(SRC, name), "utf8").replaceAll(REFERENCE_LINE, "");
    // The published package has no blitz.d.ts; bind the generated ABI globals
    // in globals.ts as well so consumers can import @blitzts/dom/globals alone.
    if (name === "globals.ts") text = 'import "./blitz-abi.ts";\n' + text;
    fs.writeFileSync(path.join(OUT, name), text);
  }
  fs.writeFileSync(path.join(OUT, "blitz-abi.ts"), makeAbiTs());
  const ffi = JSON.parse(fs.readFileSync(path.join(SRC, "ffi.json"), "utf8"));
  ffi.libraries = [];
  fs.writeFileSync(path.join(OUT, "ffi.json"), JSON.stringify(ffi, null, 2) + "\n");
  fs.writeFileSync(path.join(OUT, "index.ts"), `import "./blitz-abi.ts";\nexport * from "./dom.ts";\nexport * from "./canvas2d.ts";\nexport * from "./history.ts";\nexport * from "./observers.ts";\nexport * from "./plural-rules.ts";\n`);
  fs.copyFileSync(path.join(ROOT, "LICENSE"), path.join(OUT, "LICENSE"));

  const pkgJson = {
    name: pkgName,
    version: args.version,
    description: "Browser-style DOM, Canvas 2D and rAF layer over Blitz C ABI for scriptc AOT.",
    keywords: ["blitz", "dom", "canvas2d", "scriptc", "typescript"],
    homepage: "https://github.com/blitzts-projects/core",
    license: "MIT",
    type: "module",
    main: "./index.ts",
    types: "./index.ts",
    scriptc: { source: true },
    optionalDependencies: Object.fromEntries(
      CAPI_PLATFORMS.map((platform) => [
        scope ? `${scope}/blitz-capi-${platform}` : `blitz-capi-${platform}`,
        "latest",
      ]),
    ),
    exports: {
      ".": "./index.ts",
      "./globals": "./globals.ts",
      "./dom": "./dom.ts",
      "./canvas2d": "./canvas2d.ts",
      "./shadow-dom": "./shadow-dom.ts",
      "./observers": "./observers.ts",
      "./layout-hub": "./layout-hub.ts",
      "./abort": "./abort.ts",
      "./blob": "./blob.ts",
      "./files": "./files.ts",
      "./form-data": "./form-data.ts",
      "./fetch": "./fetch.ts",
      "./dataset": "./dataset.ts",
      "./event-base": "./event-base.ts",
      "./events": "./events.ts",
      "./storage": "./storage.ts",
      "./navigator": "./navigator.ts",
      "./css-utils": "./css-utils.ts",
      "./file-reader": "./file-reader.ts",
      "./plural-rules": "./plural-rules.ts",
      "./blitz-abi.ts": "./blitz-abi.ts",
      "./ffi.json": "./ffi.json",
      "./package.json": "./package.json",
    },
    files: ["LICENSE", "README.md", "*.ts", "ffi.json"],
    repository: {
      type: "git",
      url: "https://github.com/blitzts-projects/core.git",
      directory: "dist/npm/dom",
    },
  };
  fs.writeFileSync(path.join(OUT, "package.json"), JSON.stringify(pkgJson, null, 2) + "\n");
  fs.writeFileSync(path.join(OUT, "README.md"), readmeFor(pkgName, args.version, capiPkgName, ffi.functions.length));
  console.log(`Generated ${pkgName}@${args.version}: ${ffi.functions.length} C ABI bindings, ${CAPI_PLATFORMS.length} optional platform libraries @latest.`);

  if (args.verify) {
    const { errors, fileCount, jsCount } = verify(OUT, pkgJson);
    if (errors.length) {
      console.error(`VERIFY FAILED (${errors.length} errors):`);
      for (const err of errors) console.error(`  - ${err}`);
      process.exitCode = 1;
      return;
    }
    console.log(`Verify OK: ${fileCount} .ts files, ${jsCount} .js, 0 \`any\`, 0 \`__DEV__\`, all imports/exports resolve.`);
  }

  if (!args.publish && !args.pack) {
    console.log(`\nNext: node tools/publish/cli.mjs --pack   |   --scope ${scope} --access public --publish --yes`);
    return;
  }
  if (!npmPublish(OUT, pkgName, args)) process.exitCode = 1;
}

main();
