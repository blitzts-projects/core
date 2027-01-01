/// <reference path="./blitz.d.ts" />
//! Direct bridge to the scriptc host's native fetch. Lives in its own module so
//! `fetch` resolves to the host global instead of the `@blitzts/dom` wrapper.

/** @internal Call the host-provided native fetch implementation. */
export function hostFetch(input: string, init?: RequestInit): Promise<Response> {
  return fetch(input, init);
}
