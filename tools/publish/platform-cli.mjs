#!/usr/bin/env node
/**
 * Publish CLI for the platform-specific Blitz C ABI native library.
 *
 * Ships a stripped shared library as an optional platform npm package so npm
 * consumers can link with `scriptc` without building the Rust workspace.
 * npm tarballs are gzip-compressed, so no postinstall / decompression step is
 * needed on any platform.
 *
 * Supported targets:
 *   linux-x64    -> libblitz_capi.so      (@blitzts/blitz-capi-linux-x64)
 *   darwin-arm64 -> libblitz_capi.dylib   (@blitzts/blitz-capi-darwin-arm64)
 *   darwin-x64   -> libblitz_capi.dylib   (@blitzts/blitz-capi-darwin-x64)
 *   win32-x64    -> blitz_capi.dll        (@blitzts/blitz-capi-win32-x64)
 *
 * Usage:
 *   node tools/publish/platform-cli.mjs --pack
 *   node tools/publish/platform-cli.mjs --platform darwin-arm64 --lib <path> --pack
 *   node tools/publish/platform-cli.mjs --scope @blitzts --version 0.1.0 --publish --yes
 */
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { npmPublish, normalizeScope, parsePublishArgs } from "./npm-utils.mjs";

const ROOT = path.resolve(import.meta.dirname, "../..");

const PLATFORMS = {
  "linux-x64": {
    os: ["linux"],
    cpu: ["x64"],
    libc: ["glibc"],
    file: "libblitz_capi.so",
    systemLibraries: ["pthread", "dl", "m", "fontconfig"],
    strip: (file) => spawnSync("strip", [file], { encoding: "utf8" }),
    verify: (buf) => {
      const errors = [];
      if (buf.subarray(0, 4).toString("hex") !== "7f454c46") errors.push("not an ELF file");
      if (buf.readUInt16LE(16) !== 3) errors.push("not a shared object (ET_DYN)");
      if (buf.readUInt16LE(18) !== 62) errors.push("not x86-64 (EM_X86_64)");
      return errors;
    },
  },
  "darwin-arm64": {
    os: ["darwin"],
    cpu: ["arm64"],
    file: "libblitz_capi.dylib",
    systemLibraries: ["pthread", "dl", "m"],
    strip: (file) => spawnSync("strip", ["-x", file], { encoding: "utf8" }),
    verify: (buf) => verifyMachO(buf, 0x0100000c, "arm64"),
  },
  "darwin-x64": {
    os: ["darwin"],
    cpu: ["x64"],
    file: "libblitz_capi.dylib",
    systemLibraries: ["pthread", "dl", "m"],
    strip: (file) => spawnSync("strip", ["-x", file], { encoding: "utf8" }),
    verify: (buf) => verifyMachO(buf, 0x01000007, "x86-64"),
  },
  "win32-x64": {
    os: ["win32"],
    cpu: ["x64"],
    file: "blitz_capi.dll",
    systemLibraries: [],
    strip: null, // MSVC linkers do not ship GNU strip; emit the release DLL as-is.
    verify: (buf) => {
      const errors = [];
      if (buf.subarray(0, 2).toString("latin1") !== "MZ") errors.push("not a PE/COFF DLL (missing MZ)");
      const pe = buf.indexOf(Buffer.from("PE\0\0", "latin1"));
      if (pe < 0 || pe + 6 > buf.length) errors.push("not a PE/COFF DLL (missing PE header)");
      else if (buf.readUInt16LE(pe + 4) !== 0x8664) errors.push("not x86-64 (IMAGE_FILE_MACHINE_AMD64)");
      return errors;
    },
  },
};

function verifyMachO(buf, expectedCpu, label) {
  const errors = [];
  const magic = buf.subarray(0, 4).toString("hex");
  if (magic !== "cffaedfe" && magic !== "feedfacf") errors.push("not a 64-bit Mach-O dylib");
  else if (buf.readUInt32LE(4) !== expectedCpu) errors.push(`not ${label}`);
  return errors;
}

function readConst(name) {
  const text = fs.readFileSync(path.join(ROOT, "blitz-capi/src/abi.rs"), "utf8");
  const match = text.match(new RegExp(`pub const ${name}:\\s*u32\\s*=\\s*(\\d+)`));
  if (!match) throw new Error(`Cannot find ${name} in blitz-capi/src/abi.rs`);
  return Number(match[1]);
}

function verifyHeader(file, verifier) {
  const buf = Buffer.alloc(4096);
  const fd = fs.openSync(file, "r");
  try {
    fs.readSync(fd, buf, 0, buf.length, 0);
  } finally {
    fs.closeSync(fd);
  }
  return verifier(buf);
}

function main() {
  const args = parsePublishArgs(process.argv, { version: "0.3.0" });
  const platformKey = args.platform || `${process.platform}-${process.arch}`;
  const target = PLATFORMS[platformKey];
  if (!target) throw new Error(`Unsupported platform '${platformKey}'`);
  const srcLib = args.lib ? path.resolve(args.lib) : path.join(ROOT, "target/release", target.file);
  if (!fs.existsSync(srcLib)) {
    throw new Error(`Missing ${srcLib}: build it first with cargo build --release -p blitz-capi`);
  }
  const scope = normalizeScope(args.scope);
  const pkgName = scope ? `${scope}/blitz-capi-${platformKey}` : `blitz-capi-${platformKey}`;
  const out = path.join(ROOT, `dist/npm/blitz-capi-${platformKey}`);
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });

  const destLib = path.join(out, target.file);
  fs.copyFileSync(srcLib, destLib);
  if (target.strip) {
    const strip = target.strip(destLib);
    if (strip.status !== 0) throw new Error(`strip failed: ${(strip.stderr || "").trim()}`);
  }
  const errors = verifyHeader(destLib, target.verify);
  if (errors.length) throw new Error(`Invalid native library: ${errors.join(", ")}`);

  const abiVersion = readConst("ABI_VERSION");
  const ffiFormat = readConst("FFI_FORMAT");
  const pkgJson = {
    name: pkgName,
    version: args.version,
    description: `Blitz C ABI native shared library (${platformKey}) for scriptc AOT programs.`,
    keywords: ["blitz", "capi", "native", "scriptc", platformKey],
    homepage: "https://github.com/blitzts-projects/core",
    license: "MIT",
    os: target.os,
    cpu: target.cpu,
    ...(target.libc ? { libc: target.libc } : {}),
    files: [target.file, "README.md", "LICENSE"],
    blitzCapi: {
      abiVersion,
      ffiFormat,
      library: target.file,
      systemLibraries: target.systemLibraries,
      sourceRev: "c3884a0",
    },
    repository: {
      type: "git",
      url: "https://github.com/blitzts-projects/core.git",
      directory: `dist/npm/blitz-capi-${platformKey}`,
    },
  };
  fs.writeFileSync(path.join(out, "package.json"), JSON.stringify(pkgJson, null, 2) + "\n");
  fs.copyFileSync(path.join(ROOT, "LICENSE"), path.join(out, "LICENSE"));
  fs.writeFileSync(
    path.join(out, "README.md"),
    `# ${pkgName}\n\n` +
      `${target.file} for [Blitz](https://github.com/DioxusLabs/blitz) C ABI v${abiVersion} ` +
      `(FFI format ${ffiFormat}), used by \`scriptc build --ffi\`.\n\n` +
      `Installed automatically as an optional dependency of \`@blitzts/dom\` on ${platformKey}.\n` +
      `The \`vite-native-codemod\` CLI resolves this library automatically; to link manually set\n` +
      `\`"libraries": ["<absolute-path>/node_modules/${pkgName}/${target.file}"]\` in \`ffi.json\`.\n\n` +
      `System libraries: ${target.systemLibraries.length ? target.systemLibraries.join(", ") : "(linked by Rust)"}. ` +
      `Generated by \`node tools/publish/platform-cli.mjs\`.\n`,
  );

  const bytes = fs.statSync(destLib).size;
  console.log(`Generated ${pkgName}@${args.version}: ${target.file} ${(bytes / 1024 / 1024).toFixed(1)} MB, ABI v${abiVersion}, FFI format ${ffiFormat}.`);
  if (!args.publish && !args.pack) {
    console.log(`\nNext: node tools/publish/platform-cli.mjs --pack   |   --scope ${scope} --access public --publish --yes`);
    return;
  }
  if (!npmPublish(out, pkgName, args)) process.exitCode = 1;
}

main();
