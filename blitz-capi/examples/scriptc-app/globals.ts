/// <reference path="./blitz.d.ts" />
//! Entry-side Web global installation for scriptc.
//!
//! `ffi.json` only exports C functions; it cannot inject object globals such
//! as `window.document` or `window.localStorage`. Import this module as the
//! first statement of the native entry to expose standard Web globals on
//! `globalThis` for every module, including unmodified third-party TS sources.
//! No code changes are required in consumers.
import * as dom from "./dom.ts";

// Runtime Web globals are installed by `installGlobals()` through a plain
// `Record<string, unknown>` view of `globalThis`. No static `Object.assign` on
// `globalThis` here: scriptc derives global declarations from such assignments,
// which would shadow the standard `lib.dom.d.ts` types with Blitz's narrower
// implementation classes and split the type world in two.
dom.installGlobals();

export { installGlobals } from "./dom.ts";
