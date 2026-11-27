// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

/**
 * Process-wide native Rust FFI bridge (`libzen_fast_engine.dylib`) via Gecko js-ctypes.
 * Executes Aho-Corasick + O(N) tab organization, resident multi-token tab search,
 * RFC-3986 URL canonicalization & duplicate detection, multi-factor working-set memory
 * eviction, resident emoji + SVG icon search, SessionStore state extraction, OKLab
 * perceptual theme token generation, and CRX3-to-Gecko manifest adaptation in native Rust.
 */

import { ctypes } from "resource://gre/modules/ctypes.sys.mjs";

let nativeLib = null;
let fnOrganize = null;
let fnLoadIndex = null;
let fnQueryIndex = null;
let fnUrlsEquivalent = null;
let fnExtractHost = null;
let fnFindDuplicates = null;
let fnSelectIdleTabs = null;
let fnLoadEmojiIndex = null;
let fnQueryEmojis = null;
let fnExtractSessionEntry = null;
let fnFormatRelativeTime = null;
let fnNormalizeWhitespace = null;
let fnComputeThemeTokens = null;
let fnAdaptChromeManifest = null;
let fnFreeCString = null;
let initAttempted = false;
let lastEngineError = null;
let emojiIndexLoadedCount = 0;

/**
 * Zero-allocation fast hostname extractor (avoids `new URL()` heap overhead in tight JS loops).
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
    fnUrlsEquivalent = lib.declare(
      "zen_fast_urls_equivalent",
      ctypes.default_abi,
      ctypes.int32_t,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnExtractHost = lib.declare(
      "zen_fast_extract_host",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnFindDuplicates = lib.declare(
      "zen_fast_find_duplicate_tabs",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnSelectIdleTabs = lib.declare(
      "zen_fast_select_idle_tabs",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnLoadEmojiIndex = lib.declare(
      "zen_fast_load_emoji_index",
      ctypes.default_abi,
      ctypes.size_t,
      ctypes.char.ptr
    );
    fnQueryEmojis = lib.declare(
      "zen_fast_query_emojis_and_icons",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnExtractSessionEntry = lib.declare(
      "zen_fast_extract_session_entry",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnFormatRelativeTime = lib.declare(
      "zen_fast_format_relative_time",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.int64_t,
      ctypes.int64_t
    );
    fnNormalizeWhitespace = lib.declare(
      "zen_fast_normalize_whitespace",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr
    );
    fnComputeThemeTokens = lib.declare(
      "zen_fast_compute_theme_tokens",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr,
      ctypes.int32_t
    );
    fnAdaptChromeManifest = lib.declare(
      "zen_fast_adapt_chrome_manifest",
      ctypes.default_abi,
      ctypes.char.ptr,
      ctypes.char.ptr,
      ctypes.char.ptr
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

function readAndFreeJson(ptr, fallback = null) {
  if (!ptr || ptr.isNull()) {
    return fallback;
  }
  try {
    return JSON.parse(ptr.readString());
  } catch {
    return fallback;
  } finally {
    fnFreeCString(ptr);
  }
}

function readAndFreeString(ptr, fallback = "") {
  if (!ptr || ptr.isNull()) {
    return fallback;
  }
  try {
    return ptr.readString();
  } catch {
    return fallback;
  } finally {
    fnFreeCString(ptr);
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
  return nativeLib ? "rust-native-ffi-v2" : "js-fallback";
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
  try {
    const parsed = readAndFreeJson(fnOrganize(JSON.stringify(payload)), null);
    return Array.isArray(parsed) && parsed.length > 0 ? parsed : null;
  } catch (err) {
    console.warn("ZenFastEngine organizeTabsFast error:", err);
    return null;
  }
}

/**
 * Loads the tab search snapshot once into resident native Rust memory.
 */
export function loadSearchIndexFast(tabRecords) {
  if (!Array.isArray(tabRecords) || !initNativeSync() || !fnLoadIndex) {
    return false;
  }
  try {
    const json = JSON.stringify(tabRecords);
    if (typeof json !== "string") {
      return false;
    }
    fnLoadIndex(json);
    return true;
  } catch (err) {
    console.warn("ZenFastEngine loadSearchIndexFast error:", err);
    return false;
  }
}

/**
 * Queries the resident native Rust search index using ONLY the query string.
 */
export function querySearchIndexFast(query, limit = 18) {
  if (typeof query !== "string" || !query || !initNativeSync() || !fnQueryIndex) {
    return null;
  }
  try {
    const numLimit = Number(limit);
    const safeLimit = Number.isFinite(numLimit)
      ? Math.max(1, Math.min(1000, Math.floor(numLimit)))
      : 18;
    return readAndFreeJson(fnQueryIndex(query, safeLimit), null);
  } catch (err) {
    console.warn("ZenFastEngine querySearchIndexFast error:", err);
    return null;
  }
}

/**
 * Compares two URLs canonically ignoring `#fragment` differences in Rust
 * without allocating XPCOM `nsIURI` objects.
 */
export function urlsEquivalentFast(urlA, urlB) {
  if (!urlA || !urlB) {
    return false;
  }
  if (urlA === urlB) {
    return true;
  }
  if (initNativeSync() && fnUrlsEquivalent) {
    try {
      return fnUrlsEquivalent(String(urlA), String(urlB)) === 1;
    } catch {}
  }
  const aHash = urlA.indexOf("#");
  const bHash = urlB.indexOf("#");
  return (
    (aHash >= 0 ? urlA.slice(0, aHash) : urlA) ===
    (bHash >= 0 ? urlB.slice(0, bHash) : urlB)
  );
}

/**
 * Detects duplicate tabs per workspace using canonical tracking-stripped URLs in Rust.
 */
export function findDuplicateTabsFast(tabDescriptors) {
  if (!Array.isArray(tabDescriptors) || tabDescriptors.length < 2) {
    return [];
  }
  if (initNativeSync() && fnFindDuplicates) {
    try {
      const ids = readAndFreeJson(
        fnFindDuplicates(JSON.stringify(tabDescriptors)),
        null
      );
      if (Array.isArray(ids)) {
        return ids;
      }
    } catch (err) {
      console.warn("ZenFastEngine findDuplicateTabsFast error:", err);
    }
  }
  return [];
}

/**
 * Evaluates open tabs in Rust and returns the IDs of idle background tabs to unload.
 */
export function selectIdleTabsToUnloadFast(payload) {
  if (!initNativeSync() || !fnSelectIdleTabs) {
    return null;
  }
  try {
    const ids = readAndFreeJson(
      fnSelectIdleTabs(JSON.stringify(payload)),
      null
    );
    return Array.isArray(ids) ? ids : null;
  } catch (err) {
    console.warn("ZenFastEngine selectIdleTabsToUnloadFast error:", err);
    return null;
  }
}

/**
 * Indexes `ZenEmojisData` once into resident Rust memory.
 */
export function loadEmojiIndexFast(emojisArray) {
  if (!Array.isArray(emojisArray) || !emojisArray.length) {
    return false;
  }
  if (emojiIndexLoadedCount === emojisArray.length && nativeLib) {
    return true;
  }
  if (!initNativeSync() || !fnLoadEmojiIndex) {
    return false;
  }
  try {
    const count = Number(fnLoadEmojiIndex(JSON.stringify(emojisArray)));
    if (count > 0) {
      emojiIndexLoadedCount = count;
      return true;
    }
  } catch (err) {
    console.warn("ZenFastEngine loadEmojiIndexFast error:", err);
  }
  return false;
}

/**
 * Queries both the resident emoji index and SVG workspace icon catalog in one Rust FFI call.
 */
export function queryEmojisAndIconsFast(query) {
  if (!initNativeSync() || !fnQueryEmojis) {
    return null;
  }
  try {
    return readAndFreeJson(fnQueryEmojis(String(query || "")), null);
  } catch (err) {
    console.warn("ZenFastEngine queryEmojisAndIconsFast error:", err);
    return null;
  }
}

/**
 * Extracts `{ url, title }` of the active history entry from a raw `SessionStore.getTabState` JSON string in Rust.
 */
export function extractSessionEntryFast(tabStateJson) {
  if (!tabStateJson || typeof tabStateJson !== "string") {
    return null;
  }
  if (initNativeSync() && fnExtractSessionEntry) {
    try {
      return readAndFreeJson(fnExtractSessionEntry(tabStateJson), null);
    } catch {}
  }
  try {
    const tabState = JSON.parse(tabStateJson);
    const entry =
      tabState?.entries?.[Math.max(0, (tabState.index || 1) - 1)] ||
      tabState?.entries?.[0];
    return entry?.url ? { url: entry.url, title: entry.title || "" } : null;
  } catch {
    return null;
  }
}

/**
 * Formats a relative timestamp in Rust (`Just now`, `3 minutes ago`, etc.).
 */
export function formatRelativeTimeFast(timestampMs, nowMs = Date.now()) {
  const safeTs = Number.isFinite(timestampMs) ? Math.trunc(timestampMs) : 0;
  const safeNow = Number.isFinite(nowMs) ? Math.trunc(nowMs) : Date.now();
  if (initNativeSync() && fnFormatRelativeTime) {
    try {
      const formatted = readAndFreeString(
        fnFormatRelativeTime(
          ctypes.Int64(safeTs),
          ctypes.Int64(safeNow)
        ),
        ""
      );
      if (formatted) {
        return formatted;
      }
    } catch {}
  }
  const sec = Math.floor(Math.max(0, safeNow - safeTs) / 1000);
  if (sec < 60) {
    return "Just now";
  }
  const min = Math.floor(sec / 60);
  if (min < 60) {
    return `${min} minute${min === 1 ? "" : "s"} ago`;
  }
  const hour = Math.floor(min / 60);
  if (hour < 24) {
    return `${hour} hour${hour === 1 ? "" : "s"} ago`;
  }
  const day = Math.floor(hour / 24);
  if (day < 30) {
    return `${day} day${day === 1 ? "" : "s"} ago`;
  }
  const month = Math.floor(day / 30);
  return `${month} month${month === 1 ? "" : "s"} ago`;
}

/**
 * Collapses consecutive whitespace and trims ends in Rust.
 */
export function normalizeWhitespaceFast(raw) {
  const s = String(raw ?? "");
  if (initNativeSync() && fnNormalizeWhitespace) {
    try {
      return readAndFreeString(fnNormalizeWhitespace(s), s.trim());
    } catch {}
  }
  return s.replace(/\s+/g, " ").trim();
}

/**
 * Computes perceptual OKLab + WCAG 2.1 theme tokens in Rust.
 */
export function computeThemeTokensFast(accentColor, isDark = true) {
  if (!initNativeSync() || !fnComputeThemeTokens) {
    return null;
  }
  try {
    return readAndFreeJson(
      fnComputeThemeTokens(String(accentColor || ""), isDark ? 1 : 0),
      null
    );
  } catch {
    return null;
  }
}

/**
 * Adapts a Chrome MV2/MV3 `manifest.json` into a Gecko/Velo XPI manifest in Rust.
 */
export function adaptChromeManifestFast(manifestJson, seed = "") {
  if (!manifestJson || !initNativeSync() || !fnAdaptChromeManifest) {
    return null;
  }
  try {
    const out = readAndFreeString(
      fnAdaptChromeManifest(String(manifestJson), String(seed || "")),
      "null"
    );
    return out && out !== "null" ? out : null;
  } catch {
    return null;
  }
}
