pub const WIZARD_HTML: &str = r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
  :root {
    color-scheme: light dark;
    --wu-bg: #101218;
    --wu-surface: rgba(255,255,255,0.05);
    --wu-surface-2: rgba(255,255,255,0.09);
    --wu-input: rgba(0,0,0,0.3);
    --wu-border: rgba(255,255,255,0.12);
    --wu-text: #f1f5f9;
    --wu-muted: #94a3b8;
    --wu-accent: #38bdf8;
    --wu-accent-soft: rgba(56,189,248,0.15);
    --wu-accent-border: rgba(56,189,248,0.38);
  }
  @media (prefers-color-scheme: light) {
    :root {
      --wu-bg: #f6f8fb;
      --wu-surface: rgba(0,0,0,0.04);
      --wu-surface-2: rgba(0,0,0,0.08);
      --wu-input: #ffffff;
      --wu-border: rgba(0,0,0,0.12);
      --wu-text: #0f172a;
      --wu-muted: #475569;
      --wu-accent: #0ea5e9;
      --wu-accent-soft: rgba(14,165,233,0.12);
      --wu-accent-border: rgba(14,165,233,0.36);
    }
  }
  * { box-sizing: border-box; font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    background: var(--wu-bg); color: var(--wu-text); overflow: hidden;
  }
  .wrap { display: flex; flex-direction: column; height: 100%; padding: 28px 22px 18px; gap: 12px; }
  .top { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .title { font-size: 16px; font-weight: 700; letter-spacing: -0.01em; }
  select {
    background: var(--wu-surface); color: var(--wu-text); border: 1px solid var(--wu-border);
    border-radius: 8px; padding: 5px 10px; font-size: 12px; outline: none;
  }
  select:focus { border-color: var(--wu-accent); }
  .steps { display: flex; gap: 6px; }
  .step-pill {
    flex: 1; text-align: center; padding: 6px 8px; border-radius: 8px; font-size: 11px; font-weight: 600;
    background: var(--wu-surface); color: var(--wu-muted); border: 1px solid transparent;
    transition: all 0.14s ease;
  }
  .step-pill.active { background: var(--wu-accent-soft); color: var(--wu-accent); border-color: var(--wu-accent-border); }
  .step-pill.done { background: rgba(52,211,153,0.14); color: #10b981; }
  .panel { display: none; flex-direction: column; gap: 10px; flex: 1; min-height: 0; }
  .panel.active { display: flex; }
  .row { display: flex; gap: 8px; align-items: center; }
  input[type="text"] {
    flex: 1; min-width: 0; padding: 8px 10px; border-radius: 8px; font-size: 12px; outline: none;
    background: var(--wu-input); color: var(--wu-text); border: 1px solid var(--wu-border);
    transition: border-color 0.14s ease, box-shadow 0.14s ease;
  }
  input[type="text"]:focus { border-color: var(--wu-accent); box-shadow: 0 0 0 2px var(--wu-accent-soft); }
  button {
    padding: 8px 12px; border-radius: 8px; font-size: 12px; font-weight: 600; cursor: pointer;
    background: var(--wu-surface); color: var(--wu-text); border: 1px solid var(--wu-border);
    transition: background-color 0.12s ease, border-color 0.12s ease;
  }
  button:hover:not(:disabled) { background: var(--wu-surface-2); }
  button.primary { background: var(--wu-accent); color: #06121a; border: none; font-weight: 700; }
  button.primary:hover:not(:disabled) { opacity: 0.92; background: var(--wu-accent); }
  button:disabled { opacity: 0.45; cursor: default; }
  .box {
    flex: 1; min-height: 120px; overflow: auto; margin: 0; padding: 10px 12px; border-radius: 10px;
    background: var(--wu-input); border: 1px solid var(--wu-border);
    font-size: 11px; line-height: 1.48; white-space: pre-wrap;
    font-family: ui-monospace, SFMono-Regular, monospace; color: var(--wu-text);
  }
  .bar-wrap { display: flex; flex-direction: column; gap: 6px; padding: 12px; border-radius: 10px; background: var(--wu-surface); border: 1px solid var(--wu-border); }
  .bar-meta { display: flex; justify-content: space-between; font-size: 12px; }
  .pct { font-weight: 700; color: var(--wu-accent); font-variant-numeric: tabular-nums; }
  .track { width: 100%; height: 9px; border-radius: 999px; background: var(--wu-surface-2); overflow: hidden; }
  .fill { height: 100%; width: 0%; background: linear-gradient(90deg,var(--wu-accent),#6366f1); transition: width 0.16s ease; }
  .sub { font-size: 11px; color: var(--wu-muted); font-variant-numeric: tabular-nums; }
  .footer { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
</style>
</head>
<body>
<div class="wrap">
  <div class="top">
    <div class="title">Velo Update Wizard</div>
    <select id="edition" onchange="post({cmd:'setEdition', edition: this.value})">
      <option value="pro">Velo Pro (Gecko)</option>
      <option value="fast">Velo Fast (Chromium)</option>
      <option value="light">Velo Light (WebKit)</option>
    </select>
  </div>

  <div class="steps">
    <div id="s1" class="step-pill active">1. Select Patch</div>
    <div id="s2" class="step-pill">2. Review &amp; Verify</div>
    <div id="s3" class="step-pill">3. Install &amp; Restart</div>
  </div>

  <div id="p1" class="panel active">
    <div class="sub">Choose a remote patch URL, fetch the latest GitHub patch, or pick a local <code>.zip</code> offline:</div>
    <div class="row">
      <input id="srcInput" type="text" placeholder="https://.../VELO-patch.zip or /path/to/patch.zip" />
      <button onclick="post({cmd:'pickLocal'})">Local .zip…</button>
    </div>
    <div class="row">
      <button onclick="post({cmd:'fetchLatest'})">Check GitHub Latest</button>
      <button onclick="post({cmd:'rollback'})">Rollback Last Patch</button>
    </div>
    <div id="p1Status" class="box">Ready. Select a patch archive to inspect its changelog.md, instructions.md, and offline SHA-256 checksums.</div>
    <div class="footer">
      <button onclick="post({cmd:'close'})">Cancel</button>
      <button class="primary" onclick="post({cmd:'prepare', source: document.getElementById('srcInput').value})">Next: Inspect Patch →</button>
    </div>
  </div>

  <div id="p2" class="panel">
    <div id="p2Meta" class="sub">Verified offline checksums &amp; patch plan:</div>
    <pre id="p2Changelog" class="box"></pre>
    <div class="footer">
      <button onclick="window.__setStep(1)">← Back</button>
      <button class="primary" onclick="post({cmd:'install'})">Install &amp; Restart Browser</button>
    </div>
  </div>

  <div id="p3" class="panel">
    <div class="bar-wrap">
      <div class="bar-meta">
        <span id="stageText">Preparing…</span>
        <span id="pctText" class="pct">0%</span>
      </div>
      <div class="track"><div id="barFill" class="fill"></div></div>
      <div id="bytesText" class="sub">Starting…</div>
    </div>
    <pre id="p3Log" class="box"></pre>
  </div>
</div>
<script>
  const post = (m) => { try { window.webkit?.messageHandlers?.veloWizard?.postMessage(JSON.stringify(m)); } catch {} };
  window.__setEdition = (ed) => { document.getElementById('edition').value = ed; };
  window.__setSource = (val, msg) => {
    if (typeof val === 'string') document.getElementById('srcInput').value = val;
    if (msg) document.getElementById('p1Status').textContent = msg;
  };
  window.__setStep = (n) => {
    for (let i = 1; i <= 3; i++) {
      document.getElementById('p' + i).classList.toggle('active', i === n);
      const sp = document.getElementById('s' + i);
      sp.classList.toggle('active', i === n);
      sp.classList.toggle('done', i < n);
    }
  };
  window.__showPreview = (meta, changelog) => {
    document.getElementById('p2Meta').textContent = meta;
    document.getElementById('p2Changelog').textContent = changelog;
    window.__setStep(2);
  };
  window.__setProgress = (pct, stage, bytes, logLine) => {
    window.__setStep(3);
    const c = Math.max(0, Math.min(100, Math.round(pct)));
    document.getElementById('barFill').style.width = c + '%';
    document.getElementById('pctText').textContent = c + '%';
    if (stage) document.getElementById('stageText').textContent = stage;
    if (bytes) document.getElementById('bytesText').textContent = bytes;
    if (logLine) {
      const box = document.getElementById('p3Log');
      box.textContent += (box.textContent ? '\n' : '') + logLine;
    }
  };
</script>
</body>
</html>
"#;
