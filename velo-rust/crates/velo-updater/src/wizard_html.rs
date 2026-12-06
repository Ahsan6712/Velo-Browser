pub const WIZARD_HTML: &str = r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
  :root {
    color-scheme: light dark;
    --bg: #f5f5f7;
    --card: #ffffff;
    --card-alt: #f0f0f3;
    --border: rgba(0, 0, 0, 0.11);
    --divider: rgba(0, 0, 0, 0.08);
    --text: #1d1d1f;
    --muted: #6e6e73;
    --accent: #007aff;
    --accent-hover: #0066d6;
    --btn-bg: #ffffff;
    --btn-border: rgba(0, 0, 0, 0.16);
    --track: rgba(0, 0, 0, 0.09);
  }
  @media (prefers-color-scheme: dark) {
    :root {
      --bg: #1e1e20;
      --card: #2a2a2c;
      --card-alt: #242426;
      --border: rgba(255, 255, 255, 0.12);
      --divider: rgba(255, 255, 255, 0.09);
      --text: #f5f5f7;
      --muted: #98989d;
      --accent: #0a84ff;
      --accent-hover: #2490ff;
      --btn-bg: rgba(255, 255, 255, 0.08);
      --btn-border: rgba(255, 255, 255, 0.14);
      --track: rgba(255, 255, 255, 0.14);
    }
  }
  * { box-sizing: border-box; font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    background: var(--bg); color: var(--text); overflow: hidden;
    -webkit-font-smoothing: antialiased;
  }
  .sheet {
    display: flex; flex-direction: column; height: 100%;
    padding: 34px 24px 20px; gap: 16px;
  }
  .header {
    display: flex; align-items: center; justify-content: space-between; gap: 12px;
  }
  .header-left {
    display: flex; align-items: center; gap: 12px;
  }
  .emblem {
    width: 38px; height: 38px; border-radius: 9px;
    background: var(--card); border: 1px solid var(--border);
    display: flex; align-items: center; justify-content: center;
    font-weight: 700; font-size: 17px; color: var(--accent);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.08);
    flex-shrink: 0;
  }
  .title { font-size: 15px; font-weight: 600; letter-spacing: -0.015em; }
  .subtitle { font-size: 12px; color: var(--muted); margin-top: 1px; }
  select {
    background: var(--btn-bg); color: var(--text); border: 1px solid var(--btn-border);
    border-radius: 6px; padding: 4px 8px; font-size: 12px; outline: none;
  }
  select:focus { border-color: var(--accent); }
  .view { display: none; flex-direction: column; gap: 14px; flex: 1; min-height: 0; }
  .view.active { display: flex; }
  .inset-card {
    background: var(--card); border: 1px solid var(--border);
    border-radius: 10px; padding: 14px 16px;
    display: flex; flex-direction: column; gap: 6px;
  }
  .status-title { font-size: 13.5px; font-weight: 600; }
  .status-desc { font-size: 12.5px; color: var(--muted); line-height: 1.42; }
  .disclosure-btn {
    align-self: flex-start; border: none; background: transparent; padding: 2px 0;
    color: var(--muted); font-size: 12px; font-weight: 500; cursor: pointer;
  }
  .disclosure-btn:hover { color: var(--text); }
  .advanced-box {
    display: none; flex-direction: column; gap: 8px;
    padding: 12px 14px; border-radius: 10px;
    background: var(--card-alt); border: 1px solid var(--border);
  }
  .advanced-box.open { display: flex; }
  input[type="text"] {
    width: 100%; padding: 7px 10px; border-radius: 6px; font-size: 12.5px;
    background: var(--card); color: var(--text); border: 1px solid var(--btn-border);
    outline: none;
  }
  input[type="text"]:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 2.5px rgba(0, 122, 255, 0.22);
  }
  .notes-well {
    flex: 1; min-height: 140px; overflow-y: auto;
    padding: 14px 16px; border-radius: 10px;
    background: var(--card); border: 1px solid var(--border);
    font-size: 12.5px; line-height: 1.5;
  }
  .notes-well h1, .notes-well h2, .notes-well h3 {
    font-size: 13px; font-weight: 600; margin: 10px 0 4px;
  }
  .notes-well h1:first-child, .notes-well h2:first-child, .notes-well h3:first-child { margin-top: 0; }
  .notes-well p { margin: 4px 0; color: var(--muted); }
  .notes-well ul { margin: 4px 0 8px; padding-left: 18px; }
  .notes-well li { margin: 3px 0; }
  .notes-well code {
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 11.5px; padding: 1px 5px; border-radius: 4px;
    background: var(--card-alt); border: 1px solid var(--divider);
  }
  .notes-well hr { border: none; border-top: 1px solid var(--divider); margin: 10px 0; }
  .caption { font-size: 11.5px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .progress-card {
    background: var(--card); border: 1px solid var(--border);
    border-radius: 10px; padding: 16px;
    display: flex; flex-direction: column; gap: 10px;
  }
  .progress-top { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; }
  .track {
    width: 100%; height: 5px; border-radius: 999px;
    background: var(--track); overflow: hidden;
  }
  .fill {
    height: 100%; width: 0%; background: var(--accent);
    border-radius: 999px; transition: width 0.16s ease;
  }
  .footer {
    margin-top: auto; padding-top: 12px; border-top: 1px solid var(--divider);
    display: flex; align-items: center; justify-content: space-between; gap: 8px;
  }
  .btn-group { display: flex; align-items: center; gap: 8px; }
  button.btn {
    padding: 6px 13px; border-radius: 6px; font-size: 12.5px; font-weight: 500;
    cursor: pointer; background: var(--btn-bg); color: var(--text);
    border: 1px solid var(--btn-border);
    box-shadow: 0 0.5px 1px rgba(0, 0, 0, 0.06);
  }
  button.btn:hover:not(:disabled) { filter: brightness(0.97); }
  button.btn.primary {
    background: var(--accent); color: #ffffff; border-color: transparent; font-weight: 600;
  }
  button.btn.primary:hover:not(:disabled) { background: var(--accent-hover); filter: none; }
  button.btn:disabled { opacity: 0.45; cursor: default; }
  .spacer { flex: 1; }
</style>
</head>
<body>
<div class="sheet">
  <div class="header">
    <div class="header-left">
      <div class="emblem">V</div>
      <div>
        <div class="title">Software Update</div>
        <div id="subVersion" class="subtitle">Velo Browser 1.1.0-Beta 1</div>
      </div>
    </div>
    <select id="edition" onchange="post({cmd:'setEdition', edition: this.value})">
      <option value="pro">Velo Pro (Gecko)</option>
      <option value="fast">Velo Fast (Chromium)</option>
      <option value="light">Velo Light (WebKit)</option>
    </select>
  </div>

  <!-- View 1: Ready / Check -->
  <div id="vReady" class="view active">
    <div class="inset-card">
      <div id="statusTitle" class="status-title">Checking for updates…</div>
      <div id="statusDesc" class="status-desc">Connecting to Velo release server…</div>
    </div>

    <button id="advToggle" class="disclosure-btn" type="button" onclick="toggleAdvanced()">▸ Advanced: Enter patch URL…</button>
    <div id="advBox" class="advanced-box">
      <input id="srcInput" type="text" placeholder="https://…/VELO-patch.zip or /path/to/patch.zip" />
      <div class="btn-group">
        <button class="btn" type="button" onclick="post({cmd:'fetchLatest'})">Check Again</button>
        <div class="spacer"></div>
        <button class="btn" type="button" onclick="inspectCurrent()">Inspect URL</button>
      </div>
    </div>

    <div class="spacer"></div>
    <div class="footer">
      <div class="btn-group">
        <button class="btn" type="button" onclick="post({cmd:'pickLocal'})">Install from File…</button>
        <button class="btn" type="button" onclick="confirmRollback()">Restore Previous…</button>
      </div>
      <div class="btn-group">
        <button class="btn" type="button" onclick="post({cmd:'close'})">Close</button>
        <button id="primaryReadyBtn" class="btn primary" type="button" onclick="handleReadyPrimary()">Check Again</button>
      </div>
    </div>
  </div>

  <!-- View 2: Review Release Notes -->
  <div id="vReview" class="view">
    <div id="reviewMeta" class="caption">Verified SHA-256</div>
    <div id="notesWell" class="notes-well"></div>
    <div class="footer">
      <button class="btn" type="button" onclick="showView('vReady')">Back</button>
      <div class="btn-group">
        <button class="btn" type="button" onclick="post({cmd:'close'})">Cancel</button>
        <button class="btn primary" type="button" onclick="post({cmd:'install'})">Install &amp; Restart</button>
      </div>
    </div>
  </div>

  <!-- View 3: Installing -->
  <div id="vProgress" class="view">
    <div class="progress-card">
      <div class="progress-top">
        <div id="stageText" class="status-title">Preparing update…</div>
        <div id="bytesText" class="caption">Starting…</div>
      </div>
      <div class="track"><div id="barFill" class="fill"></div></div>
    </div>
    <div class="caption">Velo will restart automatically when installation finishes.</div>
    <div class="spacer"></div>
    <div class="footer">
      <div class="spacer"></div>
      <button id="progressDoneBtn" class="btn" type="button" disabled onclick="post({cmd:'close'})">Close</button>
    </div>
  </div>
</div>

<script>
  const post = (m) => { try { window.webkit?.messageHandlers?.veloWizard?.postMessage(JSON.stringify(m)); } catch {} };
  let readySourceUrl = '';

  function showView(id) {
    for (const v of ['vReady', 'vReview', 'vProgress']) {
      document.getElementById(v).classList.toggle('active', v === id);
    }
  }

  function toggleAdvanced() {
    const box = document.getElementById('advBox');
    const open = box.classList.toggle('open');
    document.getElementById('advToggle').textContent = (open ? '▾' : '▸') + ' Advanced: Enter patch URL…';
  }

  function inspectCurrent() {
    const val = document.getElementById('srcInput').value.trim();
    if (val) post({ cmd: 'prepare', source: val });
  }

  function handleReadyPrimary() {
    const val = readySourceUrl || document.getElementById('srcInput').value.trim();
    if (val) {
      post({ cmd: 'prepare', source: val });
    } else {
      document.getElementById('statusTitle').textContent = 'Checking for updates…';
      document.getElementById('statusDesc').textContent = 'Connecting to Velo release server…';
      post({ cmd: 'fetchLatest' });
    }
  }

  function confirmRollback() {
    if (confirm('Restore the previous Velo backup and restart the browser?')) {
      post({ cmd: 'rollback' });
    }
  }

  function appendInline(parent, text) {
    const parts = text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
    for (const part of parts) {
      if (!part) continue;
      if (part.startsWith('**') && part.endsWith('**') && part.length > 4) {
        const b = document.createElement('strong');
        b.textContent = part.slice(2, -2);
        parent.appendChild(b);
      } else if (part.startsWith('`') && part.endsWith('`') && part.length > 2) {
        const c = document.createElement('code');
        c.textContent = part.slice(1, -1);
        parent.appendChild(c);
      } else {
        parent.appendChild(document.createTextNode(part));
      }
    }
  }

  function renderMarkdown(container, md) {
    container.replaceChildren();
    const lines = String(md || '').replace(/\r\n/g, '\n').split('\n');
    let ul = null;
    for (const rawLine of lines) {
      const line = rawLine.trim();
      if (!line) {
        ul = null;
        continue;
      }
      if (line === '---') {
        ul = null;
        container.appendChild(document.createElement('hr'));
        continue;
      }
      if (line.startsWith('### ') || line.startsWith('## ') || line.startsWith('# ')) {
        ul = null;
        const h = document.createElement('h3');
        appendInline(h, line.replace(/^#+\s+/, ''));
        container.appendChild(h);
        continue;
      }
      if (line.startsWith('- ') || line.startsWith('* ')) {
        if (!ul) {
          ul = document.createElement('ul');
          container.appendChild(ul);
        }
        const li = document.createElement('li');
        appendInline(li, line.slice(2));
        ul.appendChild(li);
        continue;
      }
      ul = null;
      const p = document.createElement('p');
      appendInline(p, line);
      container.appendChild(p);
    }
  }

  window.__setEdition = (ed) => {
    document.getElementById('edition').value = ed;
    const labels = { pro: 'Velo Pro (Gecko)', fast: 'Velo Fast (Chromium)', light: 'Velo Light (WebKit)' };
    document.getElementById('subVersion').textContent = labels[ed] || 'Velo Browser 1.1.0-Beta 1';
  };

  window.__setReady = (url, title, desc, btnLabel) => {
    showView('vReady');
    readySourceUrl = url || '';
    if (typeof url === 'string') document.getElementById('srcInput').value = url;
    if (title) document.getElementById('statusTitle').textContent = title;
    if (desc) document.getElementById('statusDesc').textContent = desc;
    document.getElementById('primaryReadyBtn').textContent = btnLabel || (readySourceUrl ? 'Update Now' : 'Check Again');
  };

  window.__setSource = (val, msg) => {
    showView('vReady');
    if (typeof val === 'string') {
      readySourceUrl = val;
      document.getElementById('srcInput').value = val;
      document.getElementById('primaryReadyBtn').textContent = 'Update Now';
    }
    if (msg) {
      document.getElementById('statusTitle').textContent = val ? 'Update Package Ready' : 'Software Update';
      document.getElementById('statusDesc').textContent = msg;
    }
  };

  window.__showPreview = (meta, changelog) => {
    document.getElementById('reviewMeta').textContent = meta || 'Verified SHA-256';
    renderMarkdown(document.getElementById('notesWell'), changelog);
    showView('vReview');
  };

  window.__setProgress = (pct, stage, bytes) => {
    showView('vProgress');
    const c = Math.max(0, Math.min(100, Math.round(pct)));
    document.getElementById('barFill').style.width = c + '%';
    if (stage) document.getElementById('stageText').textContent = stage;
    if (bytes) document.getElementById('bytesText').textContent = bytes;
  };

  window.__setError = (msg) => {
    showView('vReady');
    document.getElementById('statusTitle').textContent = 'Unable to Update';
    document.getElementById('statusDesc').textContent = msg || 'An unexpected error occurred.';
    document.getElementById('primaryReadyBtn').textContent = 'Check Again';
    readySourceUrl = '';
  };

  window.addEventListener('DOMContentLoaded', () => {
    post({ cmd: 'fetchLatest' });
  });
</script>
</body>
</html>
"#;
