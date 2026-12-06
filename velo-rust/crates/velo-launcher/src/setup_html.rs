pub const SETUP_HTML: &str = r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
  :root {
    color-scheme: light dark;
    --bg: #f5f5f7;
    --card: #ffffff;
    --card-hover: #fafafa;
    --border: rgba(0, 0, 0, 0.11);
    --divider: rgba(0, 0, 0, 0.08);
    --text: #1d1d1f;
    --muted: #6e6e73;
    --accent: #007aff;
    --accent-hover: #0066d6;
    --accent-soft: rgba(0, 122, 255, 0.09);
  }
  @media (prefers-color-scheme: dark) {
    :root {
      --bg: #1e1e20;
      --card: #2a2a2c;
      --card-hover: #303033;
      --border: rgba(255, 255, 255, 0.12);
      --divider: rgba(255, 255, 255, 0.09);
      --text: #f5f5f7;
      --muted: #98989d;
      --accent: #0a84ff;
      --accent-hover: #2490ff;
      --accent-soft: rgba(10, 132, 255, 0.14);
    }
  }
  * { box-sizing: border-box; font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    background: var(--bg); color: var(--text); overflow: hidden;
    -webkit-font-smoothing: antialiased;
    user-select: none; -webkit-user-select: none;
  }
  .sheet {
    display: flex; flex-direction: column; height: 100%;
    padding: 36px 26px 20px; gap: 16px;
  }
  .header { display: flex; flex-direction: column; gap: 4px; }
  h1 { margin: 0; font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .subtitle { margin: 0; font-size: 13px; color: var(--muted); line-height: 1.4; }
  .options { display: flex; flex-direction: column; gap: 9px; }
  .option {
    display: flex; align-items: flex-start; gap: 12px;
    padding: 12px 14px; border-radius: 10px;
    background: var(--card); border: 1.5px solid var(--border);
    cursor: pointer; text-align: left; width: 100%;
    transition: background-color 0.12s ease, border-color 0.12s ease;
  }
  .option:hover { background: var(--card-hover); }
  .option.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .radio {
    width: 16px; height: 16px; border-radius: 50%;
    border: 1.5px solid var(--muted); margin-top: 2px; flex-shrink: 0;
    display: flex; align-items: center; justify-content: center;
  }
  .option.selected .radio {
    border-color: var(--accent); background: var(--accent);
  }
  .option.selected .radio::after {
    content: ''; width: 6px; height: 6px; border-radius: 50%; background: #ffffff;
  }
  .opt-body { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .opt-top { display: flex; align-items: baseline; gap: 8px; }
  .opt-name { font-size: 13.5px; font-weight: 600; color: var(--text); }
  .opt-engine { font-size: 11.5px; font-weight: 500; color: var(--muted); }
  .opt-desc { font-size: 12px; color: var(--muted); line-height: 1.38; }
  .import-row {
    display: flex; align-items: center; gap: 8px;
    font-size: 12.5px; color: var(--text); cursor: pointer;
    padding: 2px 2px;
  }
  .import-row input { width: 14px; height: 14px; accent-color: var(--accent); }
  .spacer { flex: 1; }
  .footer {
    padding-top: 12px; border-top: 1px solid var(--divider);
    display: flex; align-items: center; justify-content: space-between; gap: 12px;
  }
  .note { font-size: 11.5px; color: var(--muted); }
  button.primary {
    padding: 7px 18px; border-radius: 7px; font-size: 13px; font-weight: 600;
    background: var(--accent); color: #ffffff; border: none; cursor: pointer;
  }
  button.primary:hover { background: var(--accent-hover); }
  button.primary:disabled { opacity: 0.5; cursor: default; }
</style>
</head>
<body>
<div class="sheet">
  <div class="header">
    <h1>Choose Your Velo Engine</h1>
    <p class="subtitle">Pick your default browser mode for this Mac. You can switch anytime from Menu Bar → Update.</p>
  </div>

  <div class="options" role="radiogroup" aria-label="Velo Mode">
    <button class="option selected" type="button" data-mode="pro" onclick="pick('pro')">
      <span class="radio"></span>
      <span class="opt-body">
        <span class="opt-top"><span class="opt-name">Velo Pro</span><span class="opt-engine">Gecko · Rust Engine</span></span>
        <span class="opt-desc">Spaces, Chrome-style &amp; Grid Tab Groups, Liquid Glass, Split View, and full MV2 uBlock Origin.</span>
      </span>
    </button>

    <button class="option" type="button" data-mode="fast" onclick="pick('fast')">
      <span class="radio"></span>
      <span class="opt-body">
        <span class="opt-top"><span class="opt-name">Velo Fast</span><span class="opt-engine">Chromium · Low-RAM Tuned</span></span>
        <span class="opt-desc">Maximum compatibility for Figma, Google Docs, WebRTC audio capture, and Chrome extensions.</span>
      </span>
    </button>

    <button class="option" type="button" data-mode="light" onclick="pick('light')">
      <span class="radio"></span>
      <span class="opt-body">
        <span class="opt-top"><span class="opt-name">Velo Light</span><span class="opt-engine">macOS WebKit · Pure Rust</span></span>
        <span class="opt-desc">Ultra-minimalist native WebKit browser with sleeping tabs, lowest RAM usage, and best battery life.</span>
      </span>
    </button>
  </div>

  <label class="import-row">
    <input id="arcCheck" type="checkbox" checked />
    <span>Import Spaces &amp; Pinned Tabs from Arc / Chrome</span>
  </label>

  <div class="spacer"></div>
  <div class="footer">
    <span class="note">One unified Velo app</span>
    <button id="continueBtn" class="primary" type="button" onclick="finishSetup()">Continue</button>
  </div>
</div>

<script>
  let selectedMode = 'pro';
  function pick(mode) {
    selectedMode = mode;
    for (const el of document.querySelectorAll('.option')) {
      el.classList.toggle('selected', el.dataset.mode === mode);
    }
  }
  function finishSetup() {
    document.getElementById('continueBtn').disabled = true;
    document.getElementById('continueBtn').textContent = 'Starting Velo…';
    const importArc = !!document.getElementById('arcCheck').checked;
    try {
      window.webkit?.messageHandlers?.veloSetup?.postMessage(
        JSON.stringify({ cmd: 'complete', mode: selectedMode, importArc })
      );
    } catch {}
  }
</script>
</body>
</html>
"#;
