// Built-in WebKit page scripts & Chrome Shell HTML for Velo Light (`velo-light`).
// Implements Element Zapper (`⇧⌘H` / `⇧⌘U`), Reader Mode (`⇧⌘R`), Floating Video PiP (`⇧⌘P`),
// Shift+Click Link Peek, and the ultra-light Velo Light sidebar/top-bar UI.

pub const PAGE_BRIDGE_JS: &str = r#"
(() => {
  if (window.__veloLightInjected) return;
  window.__veloLightInjected = true;

  const post = (msg) => {
    try { window.webkit?.messageHandlers?.veloBridge?.postMessage(JSON.stringify(msg)); } catch {}
  };

  // Shift+Click Link Peek (Search parity)
  document.addEventListener('click', (e) => {
    if (!e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return;
    const a = e.target?.closest?.('a[href]');
    if (!a || !a.href || a.href.startsWith('javascript:')) return;
    e.preventDefault();
    e.stopPropagation();
    post({ type: 'peek', url: a.href, title: (a.textContent || '').trim() });
  }, true);

  // Report title updates
  const notifyTitle = () => post({ type: 'title', title: document.title || location.hostname, url: location.href });
  window.addEventListener('DOMContentLoaded', notifyTitle, { once: true });
  window.addEventListener('load', notifyTitle, { once: true });

  // Element Zapper (`⇧⌘H` — "Hide anything, for good")
  let zapperActive = false;
  let hoverBox = null;
  let lastTarget = null;

  function computeSelector(el) {
    if (!el || el === document.body || el === document.documentElement) return '';
    if (el.id && /^[a-zA-Z][a-zA-Z0-9_-]*$/.test(el.id)) return '#' + CSS.escape(el.id);
    const parts = [];
    let cur = el;
    for (let depth = 0; cur && cur.nodeType === 1 && cur !== document.body && depth < 4; depth++) {
      let seg = cur.tagName.toLowerCase();
      const cls = Array.from(cur.classList || []).filter(c => c && c.length < 40).slice(0, 2);
      if (cls.length) seg += '.' + cls.map(c => CSS.escape(c)).join('.');
      parts.unshift(seg);
      cur = cur.parentElement;
    }
    return parts.join(' > ');
  }

  window.__veloToggleZapper = () => {
    zapperActive = !zapperActive;
    if (!zapperActive) {
      hoverBox?.remove();
      hoverBox = null;
      return;
    }
    hoverBox = document.createElement('div');
    hoverBox.style.cssText = 'position:fixed;pointer-events:none;z-index:2147483647;border:2px solid #38bdf8;background:rgba(56,189,248,0.16);border-radius:6px;transition:all 0.06s ease;';
    document.documentElement.appendChild(hoverBox);
  };

  document.addEventListener('mousemove', (e) => {
    if (!zapperActive || !hoverBox) return;
    const t = document.elementFromPoint(e.clientX, e.clientY);
    if (!t || t === hoverBox) return;
    lastTarget = t;
    const r = t.getBoundingClientRect();
    hoverBox.style.left = r.left + 'px';
    hoverBox.style.top = r.top + 'px';
    hoverBox.style.width = r.width + 'px';
    hoverBox.style.height = r.height + 'px';
  }, true);

  document.addEventListener('click', (e) => {
    if (!zapperActive) return;
    e.preventDefault();
    e.stopPropagation();
    const sel = computeSelector(lastTarget || e.target);
    if (sel) {
      const style = document.createElement('style');
      style.textContent = `${sel} { display: none !important; }`;
      document.documentElement.appendChild(style);
      post({ type: 'zap', host: location.hostname, selector: sel });
    }
    window.__veloToggleZapper();
  }, true);

  // Reader Mode (`⇧⌘R`)
  window.__veloToggleReader = () => {
    const existing = document.getElementById('__velo_reader_overlay');
    if (existing) { existing.remove(); return; }
    const isLight = window.matchMedia?.('(prefers-color-scheme: light)')?.matches;
    const root = document.querySelector('article, main, [role="main"]') || document.body;
    const clone = root.cloneNode(true);
    clone.querySelectorAll('script,style,nav,aside,footer,iframe,form,button').forEach(n => n.remove());
    const overlay = document.createElement('div');
    overlay.id = '__velo_reader_overlay';
    overlay.style.cssText = `position:fixed;inset:0;z-index:2147483646;overflow-y:auto;background:${isLight ? '#f8fafc' : '#10131a'};color:${isLight ? '#0f172a' : '#e5e7eb'};padding:56px 24px 72px;font-family:Georgia,serif;line-height:1.78;font-size:19px;`;
    const closeBtn = document.createElement('button');
    closeBtn.textContent = 'Close Reader (Esc)';
    closeBtn.style.cssText = `position:fixed;top:16px;right:20px;z-index:2147483647;padding:6px 12px;border-radius:999px;border:1px solid ${isLight ? 'rgba(0,0,0,0.14)' : 'rgba(255,255,255,0.16)'};background:${isLight ? 'rgba(255,255,255,0.9)' : 'rgba(24,28,38,0.9)'};color:inherit;font-family:system-ui,-apple-system,sans-serif;font-size:12px;font-weight:600;cursor:pointer;`;
    const dismiss = () => {
      overlay.remove();
      window.removeEventListener('keydown', onEsc, true);
    };
    const onEsc = (e) => { if (e.key === 'Escape') { e.preventDefault(); dismiss(); } };
    closeBtn.onclick = dismiss;
    window.addEventListener('keydown', onEsc, true);
    const inner = document.createElement('div');
    inner.style.cssText = 'max-width:680px;margin:0 auto;';
    const h1 = document.createElement('h1');
    h1.textContent = document.title;
    h1.style.cssText = `font-family:system-ui,-apple-system,sans-serif;font-size:30px;line-height:1.25;margin-bottom:24px;color:${isLight ? '#090d16' : '#fff'};`;
    inner.appendChild(h1);
    inner.appendChild(clone);
    overlay.appendChild(closeBtn);
    overlay.appendChild(inner);
    document.documentElement.appendChild(overlay);
  };

  // Floating Video PiP (`⇧⌘P`)
  window.__veloTogglePiP = () => {
    const v = Array.from(document.querySelectorAll('video')).find(el => !el.paused) || document.querySelector('video');
    if (!v) return;
    if (typeof v.webkitSetPresentationMode === 'function') {
      v.webkitSetPresentationMode(v.webkitPresentationMode === 'picture-in-picture' ? 'inline' : 'picture-in-picture');
    } else if (document.pictureInPictureElement) {
      document.exitPictureInPicture?.();
    } else {
      v.requestPictureInPicture?.();
    }
  };
})();
"#;

pub const SHELL_HTML: &str = r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
  :root {
    color-scheme: light dark;
    --vl-bg: #10131a;
    --vl-surface: rgba(255,255,255,0.055);
    --vl-surface-2: rgba(255,255,255,0.11);
    --vl-border: rgba(255,255,255,0.1);
    --vl-text: #e8ecf4;
    --vl-muted: rgba(232,236,244,0.62);
    --vl-accent: #38bdf8;
    --vl-accent-soft: rgba(56,189,248,0.16);
  }
  @media (prefers-color-scheme: light) {
    :root {
      --vl-bg: #f3f5f9;
      --vl-surface: rgba(0,0,0,0.045);
      --vl-surface-2: rgba(0,0,0,0.085);
      --vl-border: rgba(0,0,0,0.09);
      --vl-text: #0f172a;
      --vl-muted: rgba(15,23,42,0.58);
      --vl-accent: #0ea5e9;
      --vl-accent-soft: rgba(14,165,233,0.14);
    }
  }
  * { box-sizing: border-box; user-select: none; -webkit-user-select: none; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
    background: var(--vl-bg); color: var(--vl-text); overflow: hidden;
  }
  .shell { display: flex; flex-direction: column; height: 100%; padding: 36px 10px 10px; gap: 9px; border-right: 1px solid var(--vl-border); }
  body.top-mode .shell { flex-direction: row; align-items: center; padding: 5px 12px 5px 78px; border-right: none; border-bottom: 1px solid var(--vl-border); gap: 8px; }
  .omnibox {
    width: 100%; padding: 7px 10px; border-radius: 9px;
    border: 1px solid var(--vl-border); background: var(--vl-surface);
    color: var(--vl-text); font-size: 12.5px; outline: none;
    transition: border-color 0.14s ease, background-color 0.14s ease, box-shadow 0.14s ease;
  }
  .omnibox:focus { border-color: var(--vl-accent); background: var(--vl-accent-soft); box-shadow: 0 0 0 2px var(--vl-accent-soft); }
  body.top-mode .omnibox { width: 270px; flex: 0 0 270px; }
  .spaces { display: flex; gap: 4px; flex-wrap: wrap; }
  .space-pill {
    padding: 3px 9px; border-radius: 999px; font-size: 11px; font-weight: 600;
    background: var(--vl-surface); color: var(--vl-muted); border: 1px solid transparent; cursor: pointer;
    transition: background-color 0.12s ease, color 0.12s ease;
  }
  .space-pill:hover { background: var(--vl-surface-2); color: var(--vl-text); }
  .space-pill.active { background: var(--vl-accent-soft); color: var(--vl-accent); border-color: var(--vl-accent-soft); }
  .pins { display: flex; gap: 5px; flex-wrap: wrap; }
  .pin-tile {
    width: 32px; height: 30px; border-radius: 8px; border: 1px solid var(--vl-border);
    background: var(--vl-surface); color: var(--vl-text); font-weight: 700; font-size: 12px;
    display: flex; align-items: center; justify-content: center; cursor: pointer;
    transition: background-color 0.12s ease, border-color 0.12s ease;
  }
  .pin-tile:hover { background: var(--vl-surface-2); }
  .pin-tile.active { background: var(--vl-accent); color: #06121a; border-color: var(--vl-accent); }
  .tabs { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 3px; scrollbar-width: thin; }
  .tabs::-webkit-scrollbar { width: 5px; height: 5px; }
  .tabs::-webkit-scrollbar-thumb { background: var(--vl-surface-2); border-radius: 999px; }
  body.top-mode .tabs { flex-direction: row; overflow-x: auto; overflow-y: hidden; align-items: center; }
  .tab-row {
    display: flex; align-items: center; justify-content: space-between; gap: 6px;
    padding: 6px 9px; border-radius: 8px; font-size: 12px; color: var(--vl-muted);
    background: transparent; border: none; text-align: left; cursor: pointer; min-width: 0;
    transition: background-color 0.12s ease, color 0.12s ease;
  }
  .tab-row:hover { background: var(--vl-surface); color: var(--vl-text); }
  .tab-row.active { background: var(--vl-surface-2); color: var(--vl-text); font-weight: 600; }
  .tab-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
  .sleep-badge { font-size: 10px; opacity: 0.6; }
  .footer { display: flex; gap: 5px; flex-wrap: wrap; padding-top: 7px; border-top: 1px solid var(--vl-border); }
  body.top-mode .footer { border-top: none; padding-top: 0; flex-wrap: nowrap; }
  .mini-btn {
    padding: 4px 8px; border-radius: 7px; border: 1px solid var(--vl-border);
    background: var(--vl-surface); color: var(--vl-muted); font-size: 11px; font-weight: 600; cursor: pointer;
    transition: background-color 0.12s ease, color 0.12s ease, border-color 0.12s ease;
  }
  .mini-btn:hover { background: var(--vl-surface-2); color: var(--vl-text); }
  .mini-btn.on { border-color: var(--vl-accent); color: var(--vl-accent); background: var(--vl-accent-soft); }
</style>
</head>
<body>
  <div class="shell">
    <input id="omni" class="omnibox" placeholder="Search or enter address (⌘L)" spellcheck="false" />
    <div id="spaces" class="spaces"></div>
    <div id="pins" class="pins"></div>
    <div id="tabs" class="tabs"></div>
    <div class="footer">
      <button class="mini-btn" onclick="send({cmd:'newTab'})" title="New Tab (⌘T)">+ Tab</button>
      <button id="shieldBtn" class="mini-btn on" onclick="send({cmd:'toggleShield'})" title="Network Ad & Tracker Shield">Shield</button>
      <button id="awakeBtn" class="mini-btn" onclick="send({cmd:'toggleAwake'})" title="Keep Selected Site Awake">Awake</button>
      <button class="mini-btn" onclick="send({cmd:'zap'})" title="Hide Element (⇧⌘H)">Zap</button>
      <button class="mini-btn" onclick="send({cmd:'importArc'})" title="Bring Spaces & Pins Over from Arc/Chrome">Arc Import</button>
    </div>
  </div>
<script>
  const send = (obj) => {
    try { window.webkit?.messageHandlers?.veloShell?.postMessage(JSON.stringify(obj)); } catch {}
  };
  const omni = document.getElementById('omni');
  omni.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      send({ cmd: 'navigate', input: omni.value });
      omni.blur();
    }
  });
  window.__veloFocusOmni = (val) => {
    if (typeof val === 'string') omni.value = val;
    omni.focus();
    omni.select();
  };
  window.__veloRender = (state) => {
    document.body.classList.toggle('top-mode', !state.verticalTabs);
    if (document.activeElement !== omni) omni.value = state.activeUrl || '';
    document.getElementById('shieldBtn').classList.toggle('on', !!state.shieldActive);
    document.getElementById('awakeBtn').classList.toggle('on', !!state.siteAwake);

    const spEl = document.getElementById('spaces');
    spEl.replaceChildren();
    for (const sp of state.spaces) {
      const b = document.createElement('button');
      b.className = 'space-pill' + (sp.id === state.activeSpaceId ? ' active' : '');
      b.textContent = sp.name;
      b.onclick = () => send({ cmd: 'switchSpace', id: sp.id });
      spEl.appendChild(b);
    }

    const pinsEl = document.getElementById('pins');
    const tabsEl = document.getElementById('tabs');
    pinsEl.replaceChildren();
    tabsEl.replaceChildren();
    for (const t of state.tabs) {
      if (t.spaceId !== state.activeSpaceId) continue;
      if (t.pinned) {
        const p = document.createElement('button');
        p.className = 'pin-tile' + (t.id === state.activeTabId ? ' active' : '');
        p.title = t.title + (t.asleep ? ' (Sleeping)' : '');
        p.textContent = (t.title || 'V').trim().charAt(0).toUpperCase();
        p.onclick = () => send({ cmd: 'selectTab', id: t.id });
        pinsEl.appendChild(p);
      } else {
        const r = document.createElement('button');
        r.className = 'tab-row' + (t.id === state.activeTabId ? ' active' : '');
        const span = document.createElement('span');
        span.className = 'tab-title';
        span.textContent = t.title || t.url;
        r.appendChild(span);
        if (t.asleep) {
          const z = document.createElement('span');
          z.className = 'sleep-badge';
          z.textContent = 'zzz';
          r.appendChild(z);
        }
        r.onclick = () => send({ cmd: 'selectTab', id: t.id });
        tabsEl.appendChild(r);
      }
    }
  };
</script>
</body>
</html>
"#;
