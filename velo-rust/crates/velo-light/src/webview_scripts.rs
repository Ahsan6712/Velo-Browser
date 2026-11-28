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
    const root = document.querySelector('article, main, [role="main"]') || document.body;
    const clone = root.cloneNode(true);
    clone.querySelectorAll('script,style,nav,aside,footer,iframe,form,button').forEach(n => n.remove());
    const overlay = document.createElement('div');
    overlay.id = '__velo_reader_overlay';
    overlay.style.cssText = 'position:fixed;inset:0;z-index:2147483646;overflow-y:auto;background:#111318;color:#e5e7eb;padding:56px 24px;font-family:Georgia,serif;line-height:1.75;font-size:19px;';
    const inner = document.createElement('div');
    inner.style.cssText = 'max-width:680px;margin:0 auto;';
    const h1 = document.createElement('h1');
    h1.textContent = document.title;
    h1.style.cssText = 'font-family:system-ui,-apple-system,sans-serif;font-size:30px;line-height:1.25;margin-bottom:24px;color:#fff;';
    inner.appendChild(h1);
    inner.appendChild(clone);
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
  * { box-sizing: border-box; user-select: none; -webkit-user-select: none; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
    background: #12141a; color: #e8ecf4; overflow: hidden;
  }
  .shell { display: flex; flex-direction: column; height: 100%; padding: 34px 10px 10px; gap: 8px; border-right: 1px solid rgba(255,255,255,0.08); }
  body.top-mode .shell { flex-direction: row; align-items: center; padding: 4px 12px 4px 78px; border-right: none; border-bottom: 1px solid rgba(255,255,255,0.08); }
  .omnibox {
    width: 100%; padding: 7px 10px; border-radius: 9px;
    border: 1px solid rgba(255,255,255,0.12); background: rgba(255,255,255,0.06);
    color: #f8fafc; font-size: 12.5px; outline: none;
  }
  .omnibox:focus { border-color: #38bdf8; background: rgba(56,189,248,0.10); }
  body.top-mode .omnibox { width: 280px; flex: 0 0 280px; }
  .spaces { display: flex; gap: 4px; flex-wrap: wrap; }
  .space-pill {
    padding: 3px 8px; border-radius: 999px; font-size: 11px; font-weight: 600;
    background: rgba(255,255,255,0.05); color: #94a3b8; border: none; cursor: pointer;
  }
  .space-pill.active { background: rgba(56,189,248,0.2); color: #38bdf8; }
  .pins { display: flex; gap: 5px; flex-wrap: wrap; }
  .pin-tile {
    width: 32px; height: 30px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.09);
    background: rgba(255,255,255,0.05); color: #f1f5f9; font-weight: 700; font-size: 12px;
    display: flex; align-items: center; justify-content: center; cursor: pointer;
  }
  .pin-tile.active { background: #38bdf8; color: #081018; border-color: #38bdf8; }
  .tabs { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 3px; }
  body.top-mode .tabs { flex-direction: row; overflow-x: auto; overflow-y: hidden; align-items: center; }
  .tab-row {
    display: flex; align-items: center; justify-content: space-between; gap: 6px;
    padding: 6px 9px; border-radius: 8px; font-size: 12px; color: #cbd5e1;
    background: transparent; border: none; text-align: left; cursor: pointer; min-width: 0;
  }
  .tab-row:hover { background: rgba(255,255,255,0.06); }
  .tab-row.active { background: rgba(255,255,255,0.12); color: #fff; font-weight: 600; }
  .tab-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
  .sleep-badge { font-size: 10px; opacity: 0.55; }
  .footer { display: flex; gap: 4px; flex-wrap: wrap; padding-top: 6px; border-top: 1px solid rgba(255,255,255,0.07); }
  body.top-mode .footer { border-top: none; padding-top: 0; }
  .mini-btn {
    padding: 4px 7px; border-radius: 7px; border: 1px solid rgba(255,255,255,0.11);
    background: rgba(255,255,255,0.04); color: #cbd5e1; font-size: 11px; cursor: pointer;
  }
  .mini-btn.on { border-color: rgba(52,211,153,0.45); color: #34d399; }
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
