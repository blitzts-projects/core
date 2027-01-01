/// <reference path="./blitz.d.ts" />
//! Promise-based `fetch()` over the Blitz async network C ABI.
//!
//! Responses are delivered by the engine during `document.resolve()` (or an
//! explicit `blitzDocumentDrainFetches`), so `fetch()` returns a real Promise
//! and `await` works in scriptc-compiled programs. No network stack is required
//! inside the JS layer: the C ABI uses `reqwest` by default, or delegates to a
//! host-provided `setNetworkProvider` callback.

import { AbortError } from "./abort.ts";
import { Blob, FormData, encodeFormData, formDataBoundary } from "./form-data.ts";

const fetchDecoder = new TextDecoder();
const fetchEncoder = new TextEncoder();

function normalizeName(name: string): string {
  return name.toLowerCase();
}

export type HeadersInit = Headers | [string, string][] | Record<string, string>;

export class Headers {
  private map: Map<string, string> = new Map<string, string>();

  constructor(init?: HeadersInit | null) {
    if (init === undefined || init === null) return;
    if (init instanceof Headers) {
      const entries = init.entries();
      for (let i = 0; i < entries.length; i++) this.append(entries[i][0], entries[i][1]);
      return;
    }
    if (Array.isArray(init)) {
      for (let i = 0; i < init.length; i++) this.append(init[i][0], init[i][1]);
      return;
    }
    const keys = Object.keys(init);
    for (let i = 0; i < keys.length; i++) this.append(keys[i], init[keys[i]]);
  }

  append(name: string, value: string): void {
    const key = normalizeName(name);
    const existing = this.map.get(key);
    this.map.set(key, existing === undefined ? value : existing + ", " + value);
  }
  delete(name: string): void {
    this.map.delete(normalizeName(name));
  }
  get(name: string): string | null {
    const value = this.map.get(normalizeName(name));
    return value === undefined ? null : value;
  }
  has(name: string): boolean {
    return this.map.has(normalizeName(name));
  }
  set(name: string, value: string): void {
    this.map.set(normalizeName(name), value);
  }
  forEach(callback: (value: string, key: string) => void): void {
    const entries = this.entries();
    for (let i = 0; i < entries.length; i++) callback(entries[i][1], entries[i][0]);
  }
  entries(): [string, string][] {
    const pairs: [string, string][] = [];
    const keys: string[] = [];
    this.map.forEach((_value: string, key: string) => {
      keys.push(key);
    });
    for (let i = 0; i < keys.length; i++) {
      const key = keys[i];
      const value = this.map.get(key);
      if (value !== undefined) pairs.push([key, value]);
    }
    return pairs;
  }
  keys(): string[] {
    const keys: string[] = [];
    this.map.forEach((_value: string, key: string) => {
      keys.push(key);
    });
    return keys;
  }
  values(): string[] {
    const out: string[] = [];
    const pairs = this.entries();
    for (let i = 0; i < pairs.length; i++) out.push(pairs[i][1]);
    return out;
  }
  toJSON(): [string, string][] {
    return this.entries();
  }
}

/// Request body types: `string`, `Uint8Array`, `ArrayBuffer`, `Blob`, `FormData`.
/// ScriptC cannot statically lower `ArrayBuffer` in a union alongside other
/// typed class arms, so the declared type is widened to `string | object` and
/// `encodeBody` validates the concrete runtime type.
export type BodyInit = string | object;

export interface RequestInit {
  method?: string;
  headers?: HeadersInit;
  body?: BodyInit | null;
  signal?: AbortSignal | null;
}

interface EncodedBody {
  bytes: Uint8Array;
  contentType: string;
}

function encodeBody(body: BodyInit | null | undefined): EncodedBody {
  if (body === undefined || body === null) return { bytes: new Uint8Array(0), contentType: "" };
  if (typeof body === "string") return { bytes: fetchEncoder.encode(body), contentType: "text/plain;charset=UTF-8" };
  if (body instanceof ArrayBuffer) return { bytes: new Uint8Array(body as ArrayBuffer), contentType: "" };
  if (body instanceof Uint8Array) return { bytes: body as Uint8Array, contentType: "" };
  if (body instanceof FormData) {
    const boundary = formDataBoundary();
    return { bytes: encodeFormData(body, boundary), contentType: "multipart/form-data; boundary=" + boundary };
  }
  if (body instanceof Blob) {
    return { bytes: (body as Blob)._bytes(), contentType: (body as Blob).type === "" ? "" : (body as Blob).type };
  }
  throw new TypeError("Unsupported fetch body type");
}

export class Request {
  readonly url: string;
  readonly method: string;
  readonly headers: Headers;
  readonly body: Uint8Array;
  readonly contentType: string;
  readonly signal: AbortSignal | null;

  constructor(input: string | Request, init?: RequestInit) {
    if (typeof input === "string") {
      this.url = input;
      this.method = init !== undefined && init.method !== undefined ? init.method.toUpperCase() : "GET";
      this.headers = new Headers(init !== undefined ? init.headers : null);
      const encoded = encodeBody(init !== undefined ? init.body : null);
      this.body = encoded.bytes;
      this.contentType = encoded.contentType;
      this.signal = init !== undefined && init.signal !== undefined ? init.signal : null;
    } else {
      this.url = input.url;
      this.method = init !== undefined && init.method !== undefined ? init.method.toUpperCase() : input.method;
      this.headers = new Headers(init !== undefined && init.headers !== undefined ? init.headers : input.headers);
      if (init !== undefined && init.body !== undefined && init.body !== null) {
        const encoded = encodeBody(init.body);
        this.body = encoded.bytes;
        this.contentType = encoded.contentType;
      } else {
        this.body = input.body;
        this.contentType = input.contentType;
      }
      this.signal = init !== undefined && init.signal !== undefined ? init.signal : input.signal;
    }
  }
}

function statusTextFor(status: number): string {
  switch (status) {
    case 200: return "OK";
    case 201: return "Created";
    case 202: return "Accepted";
    case 204: return "No Content";
    case 301: return "Moved Permanently";
    case 302: return "Found";
    case 304: return "Not Modified";
    case 400: return "Bad Request";
    case 401: return "Unauthorized";
    case 403: return "Forbidden";
    case 404: return "Not Found";
    case 405: return "Method Not Allowed";
    case 409: return "Conflict";
    case 413: return "Payload Too Large";
    case 422: return "Unprocessable Entity";
    case 429: return "Too Many Requests";
    case 500: return "Internal Server Error";
    case 502: return "Bad Gateway";
    case 503: return "Service Unavailable";
    case 504: return "Gateway Timeout";
    default: return "";
  }
}

export class Response {
  readonly status: number;
  readonly statusText: string;
  readonly ok: boolean;
  readonly headers: Headers;
  readonly body: Uint8Array;

  constructor(body: Uint8Array, status: number, headers: Headers) {
    this.body = body;
    this.status = status;
    this.statusText = statusTextFor(status);
    this.ok = status >= 200 && status < 300;
    this.headers = headers;
  }

  text(): Promise<string> {
    return Promise.resolve(fetchDecoder.decode(this.body));
  }
  json(): Promise<unknown> {
    return Promise.resolve(JSON.parse(fetchDecoder.decode(this.body)) as unknown);
  }
  arrayBuffer(): Promise<ArrayBuffer> {
    const copy = new Uint8Array(this.body.length);
    copy.set(this.body);
    return Promise.resolve(copy.buffer as ArrayBuffer);
  }
  clone(): Response {
    return new Response(this.body, this.status, this.headers);
  }
}

interface PendingFetch {
  resolve: (response: Response) => void;
  reject: (error: Error) => void;
  signal: AbortSignal | null;
  onAbort: (() => void) | null;
}

function abortError(reason: unknown): Error {
  if (reason instanceof AbortError) return reason;
  if (reason instanceof Error && reason.name === "AbortError") return reason;
  if (typeof reason === "string") return new AbortError(reason);
  // Host AbortSignal.timeout() uses a TimeoutError reason, but fetch must
  // reject with AbortError per the Web standard.
  if (reason instanceof Error) return new AbortError(reason.message);
  return new AbortError();
}

export type NetworkProvider = (
  doc: number,
  id: number,
  method: string,
  url: string,
  headersJson: string,
  body: Uint8Array,
) => void;

let networkProvider: NetworkProvider | null = null;
let currentDoc: number = 0;
let currentEngine: number = 0;
const pendingByEngine = new Map<number, Map<number, PendingFetch>>();
const fetchEngines = new Map<number, boolean>();

/** Bind `fetch()` to the active document/engine whenever `setDocument` is called. */
export function setFetchContext(doc: number, engine: number): void {
  currentDoc = doc;
  currentEngine = engine;
}

function pendingMap(engine: number): Map<number, PendingFetch> {
  let map = pendingByEngine.get(engine);
  if (map === undefined) {
    map = new Map<number, PendingFetch>();
    pendingByEngine.set(engine, map);
  }
  return map;
}

function ensureFetchCallback(targetEngine: number): void {
  if (fetchEngines.get(targetEngine) === true) return;
  fetchEngines.set(targetEngine, true);
  blitzSetFetchResponseCallback(targetEngine, (doc: number, id: number, status: number, headersJson: string, body: Uint8Array) => {
    const map = pendingByEngine.get(targetEngine);
    const pending = map === undefined ? undefined : map.get(id);
    if (pending === undefined) return;
    map?.delete(id);
    if (pending.signal !== null && pending.onAbort !== null) {
      pending.signal.removeEventListener("abort", pending.onAbort);
    }
    if (status === 0) {
      pending.reject(new Error(fetchDecoder.decode(body)));
      return;
    }
    const headers = new Headers(JSON.parse(headersJson) as [string, string][]);
    pending.resolve(new Response(body, status, headers));
  });
  if (networkProvider !== null) {
    blitzSetNetworkCallback(targetEngine, (doc: number, id: number, method: string, url: string, headersJson: string, body: Uint8Array) => {
      const handler = networkProvider;
      if (handler !== null) handler(doc, id, method, url, headersJson, body);
    }, 1);
  }
}

/** Install a custom async network provider; pass `null` to restore built-in reqwest. */
export function setNetworkProvider(provider: NetworkProvider | null): void {
  networkProvider = provider;
  const engines: number[] = [];
  fetchEngines.forEach((_active: boolean, targetEngine: number) => {
    engines.push(targetEngine);
  });
  for (let i = 0; i < engines.length; i++) {
    const targetEngine = engines[i];
    if (provider === null) {
      blitzSetNetworkCallback(targetEngine, (_doc: number, _id: number, _method: string, _url: string, _headersJson: string, _body: Uint8Array) => {}, 0);
    } else {
      blitzSetNetworkCallback(targetEngine, (doc: number, id: number, method: string, url: string, headersJson: string, body: Uint8Array) => {
        const handler = networkProvider;
        if (handler !== null) handler(doc, id, method, url, headersJson, body);
      }, 1);
    }
  }
}

/** Start an async HTTP request via the engine's network bridge. */
export function fetch(input: string | Request, init?: RequestInit): Promise<Response> {
  const request = new Request(input, init);
  if (request.signal !== null && request.signal.aborted) {
    return Promise.reject(abortError(request.signal.reason));
  }
  if (request.contentType !== "" && !request.headers.has("content-type")) {
    request.headers.set("Content-Type", request.contentType);
  }
  const targetEngine = currentEngine;
  const doc = currentDoc;
  ensureFetchCallback(targetEngine);
  return new Promise<Response>((resolve, reject) => {
    const id = blitzDocumentFetchStart(
      doc,
      request.method,
      request.url,
      JSON.stringify(request.headers.toJSON()),
      request.body,
    );
    if (id === 0) {
      reject(new Error("fetch failed to start: " + request.url));
      return;
    }
    const signal = request.signal;
    let onAbort: (() => void) | null = null;
    if (signal !== null) {
      onAbort = () => {
        const map = pendingByEngine.get(targetEngine);
        if (map === undefined || !map.has(id)) return;
        map.delete(id);
        blitzDocumentFetchAbort(doc, id);
        reject(abortError(signal.reason));
      };
      signal.addEventListener("abort", onAbort);
    }
    pendingMap(targetEngine).set(id, { resolve, reject, signal, onAbort });
  });
}
