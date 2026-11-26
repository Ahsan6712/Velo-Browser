// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Process-wide native Rust FFI bridge (`libzen_fast_engine.dylib`) via Gecko js-ctypes.
 * Executes Aho-Corasick + O(N) tab organization and resident in-memory multi-token tab
 * search directly in-process in native arm64 Rust machine code (zero subprocess fork/exec,
 * zero IPC pipes, zero per-keystroke tab serialization, zero data loss).
 */

import { ctypes } from "resource://gre/modules/ctypes.sys.mjs";

let nativeLib = null;
let fnOrganize = null;
let fnLoadIndex = null;
let fnQueryIndex = null;
let fnFreeCString = null;
let initAttempted = false;
let lastEngineError = null;

/**
 * Zero-allocation fast hostname extractor (avoids `new URL()` heap overhead in hot loops).
 */
export function extractHostFast(spec) {
  if (!spec || typeof spec !== "string") {
    return "";
  }
  const schemeIdx = spec.indexOf("://");
  if (schemeIdx < 0) {
    return "";
  }
  let start = schemeIdx + 3;
  const len = spec.length;
  let slashIdx = spec.indexOf("/", start);
  if (slashIdx < 0) {
    slashIdx = len;
  }
  const atIdx = spec.indexOf("@", start);
  if (atIdx >= 0 && atIdx < slashIdx) {
    start = atIdx + 1;
  }
  let end = slashIdx;
  const qIdx = spec.indexOf("?", start);
  if (qIdx >= 0 && qIdx < end) {
    end = qIdx;
  }
  const hashIdx = spec.indexOf("#", start);
  if (hashIdx >= 0 && hashIdx < end) {
    end = hashIdx;
  }
  if (start < end && spec.charCodeAt(start) !== 91) {
    const colonIdx = spec.indexOf(":", start);
    if (colonIdx >= 0 && colonIdx < end) {
      end = colonIdx;
    }
  }
  if (end <= start) {
    return "";
  }
  let host = spec.slice(start, end).toLowerCase();
  if (host.startsWith("www.")) {
    host = host.slice(4);
  }
  return host;
}

function initNativeSync() {
  if (nativeLib) {
    return true;
  }
  if (initAttempted) {
    return false;
  }
  initAttempted = true;
  try {
    const libName = ctypes.libraryName("zen_fast_engine");
    const libFile = Services.dirsvc.get("GreBinD", Ci.nsIFile);
    libFile.append(libName);
    if (!libFile.exists()) {
      throw new Error(`Native Rust library not found at ${libFile.path}`);
    }
    const lib = ctypes.open(libFile.path);
    fnOrganize = lib.declare(
      "zen_fast_organize_json",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnLoadIndex = lib.declare(
      "zen_fast_load_search_index",
      ctypes.default_abi,
      ctypes.size_t,
      ctypes.char.ptr
    );
    fnQueryIndex = lib.declare(
      "zen_fast_query_search_index",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr,
      ctypes.size_t
    );
    fnFreeCString = lib.declare(
      "zen_fast_free_cstring",
      ctypes.default_abi,
      ctypes.void_t,
      ctypes.char.ptr
    );
    nativeLib = lib;
    lastEngineError = null;
    return true;
  } catch (err) {
    lastEngineError = String(err);
    console.warn("ZenFastEngine native Rust FFI init failed:", err);
    return false;
  }
}

export function ensureNativeReady() {
  return Promise.resolve(initNativeSync());
}

export function isNativeReady() {
  return !!nativeLib;
}

// Backwards-compatible aliases
export const ensureWasmReady = ensureNativeReady;
export const isWasmReady = isNativeReady;

export function getBackendName() {
  return nativeLib ? "rust-native-ffi" : "js-fallback";
}

export function getLastWasmError() {
  return lastEngineError;
}

/**
 * Organizes tabs in-process using native arm64 Rust Aho-Corasick + O(N) engine.
 */
export async function organizeTabsFast(payload) {
  if (!initNativeSync() || !fnOrganize) {
    return null;
  }
  let ptr = null;
  try {
    ptr = fnOrganize(JSON.stringify(payload));
    if (!ptr || ptr.isNull()) {
      return null;
    }
    const parsed = JSON.parse(ptr.readString());
    return Array.isArray(parsed) && parsed.length > 0 ? parsed : null;
  } catch (err) {
    console.warn("ZenFastEngine organizeTabsFast error:", err);
    return null;
  } finally {
    if (ptr && !ptr.isNull()) {
      fnFreeCString(ptr);
    }
  }
}

/**
 * Loads the tab search snapshot once into resident native Rust memory.
 */
export function loadSearchIndexFast(tabRecords) {
  if (!initNativeSync() || !fnLoadIndex) {
    return false;
  }
  try {
    fnLoadIndex(JSON.stringify(tabRecords));
    return true;
  } catch (err) {
    console.warn("ZenFastEngine loadSearchIndexFast error:", err);
    return false;
  }
}

/**
 * Queries the resident native Rust search index using ONLY the query string
 * (zero per-keystroke tab serialization, O(N + K log K) ranking in native Rust).
 */
export function querySearchIndexFast(query, limit = 18) {
  if (!query || !initNativeSync() || !fnQueryIndex) {
    return null;
  }
  let ptr = null;
  try {
    ptr = fnQueryIndex(query, limit);
    if (!ptr || ptr.isNull()) {
      return null;
    }
    return JSON.parse(ptr.readString());
  } catch (err) {
    console.warn("ZenFastEngine querySearchIndexFast error:", err);
    return null;
  } finally {
    if (ptr && !ptr.isNull()) {
      fnFreeCString(ptr);
    }
  }
}
