#!/usr/bin/env node
/**
 * Shared npm publish helpers for the @blitzts native packages.
 */
import { spawnSync } from "node:child_process";

export function parsePublishArgs(argv, defaults = {}) {
  const args = {
    scope: "@blitzts",
    version: "0.1.0",
    tag: "latest",
    registry: "",
    access: "public",
    publish: false,
    pack: false,
    yes: false,
    verify: true,
    ...defaults,
  };
  const flags = new Set(["publish", "pack", "yes", "verify"]);
  for (let i = 2; i < argv.length; i++) {
    const raw = argv[i];
    if (!raw.startsWith("--")) continue;
    const key = raw.slice(2);
    if (flags.has(key)) args[key] = key === "verify" ? false : true;
    else if (key === "no-verify") args.verify = false;
    else if (i + 1 < argv.length) args[key] = argv[++i];
    else throw new Error(`Missing value for --${key}`);
  }
  return args;
}

export function normalizeScope(scope) {
  return scope ? (scope.startsWith("@") ? scope : `@${scope}`) : "";
}

export function npmPublish(dir, pkgName, args) {
  // Node 22 refuses to spawn .cmd files directly on Windows without shell:true.
  const npmCmd = "npm";
  const spawnOpts = { encoding: "utf8", shell: process.platform === "win32" };
  if (args.publish) {
    const viewArgs = ["view", `${pkgName}@${args.version}`, "version"];
    if (args.registry) viewArgs.push("--registry", args.registry);
    const view = spawnSync(npmCmd, viewArgs, spawnOpts);
    if (view.status === 0 && view.stdout.trim()) {
      console.log(`Skip ${pkgName}@${args.version} (already published)`);
      return true;
    }
  }
  const npmArgs = args.pack ? ["pack", "--dry-run", dir] : ["publish", dir, "--tag", args.tag];
  if (args.registry) npmArgs.push("--registry", args.registry);
  if (args.access) npmArgs.push("--access", args.access);
  if (args.publish && args.yes) npmArgs.push("--yes");
  console.log(`\n$ npm ${npmArgs.join(" ")}`);
  const result = spawnSync(npmCmd, npmArgs, spawnOpts);
  if (result.stdout) process.stdout.write(result.stdout);
  if (result.stderr) process.stderr.write(result.stderr);
  const output = (result.stdout ?? "") + (result.stderr ?? "");
  if (result.status !== 0) {
    if (args.publish && /cannot publish over the previously published versions|EPUBLISHCONFLICT/i.test(output)) {
      console.log(`Skip ${pkgName}@${args.version} (already published)`);
      return true;
    }
    console.error(`npm ${args.pack ? "pack" : "publish"} failed for ${pkgName}`);
    return false;
  }
  return true;
}
