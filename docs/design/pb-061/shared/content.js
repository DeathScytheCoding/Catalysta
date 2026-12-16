// Shared content for the PB-061 design concepts (D-051).
//
// Every concept shows the same screens with the same words and numbers, so the
// Product Owner compares design, not content. Each concept's page lays out its
// own shell and places this content with `data-slot` attributes; the context
// meter is drawn by each concept from `CATALYSTA.ctx`.
//
// Mockups only: nothing here talks to the core.
(function () {
  'use strict';

  const fmt = (n) => n.toLocaleString('en-US');

  // Context numbers follow CX-6: InputBudget = (W - R) x (1 - M).
  const ctx = {
    window: 40960,
    reserve: 8192, // reasoning level High
    marginPercent: 10,
    budget: 29491,
    estimate: 22610,
    lastIn: 21904,
    lastOut: 688,
    level: 2,
    levels: [50, 70, 85],
    segments: [
      { key: 'system', label: 'System and tools', tokens: 2410 },
      { key: 'pinned', label: 'Pinned', tokens: 1880 },
      { key: 'summaries', label: 'Summaries', tokens: 1240 },
      { key: 'conversation', label: 'Conversation', tokens: 9630 },
      { key: 'tools', label: 'Tool output', tokens: 7450 },
    ],
  };
  ctx.percent = Math.round((ctx.estimate / ctx.budget) * 100);
  ctx.free = ctx.budget - ctx.estimate;
  ctx.levelText = [
    'Plenty of room',
    'Filling up',
    'Trimming old tool output',
    'Compacting soon',
  ][ctx.level];
  ctx.usedText = `${fmt(ctx.estimate)} of ${fmt(ctx.budget)} input tokens`;
  ctx.lastText = `Last reply used ${fmt(ctx.lastIn)} in and ${fmt(ctx.lastOut)} out`;
  ctx.freeText = `Room for about ${fmt(ctx.free)} more tokens`;

  const icons = {
    chat: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5.5h16v10H9l-5 4z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>',
    settings:
      '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 7h14M5 12h14M5 17h14" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="9" cy="7" r="2" fill="var(--icon-fill, #fff)" stroke="currentColor" stroke-width="1.6"/><circle cx="15" cy="12" r="2" fill="var(--icon-fill, #fff)" stroke="currentColor" stroke-width="1.6"/><circle cx="8" cy="17" r="2" fill="var(--icon-fill, #fff)" stroke="currentColor" stroke-width="1.6"/></svg>',
    workspace:
      '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3.5" y="4.5" width="17" height="15" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M9 4.5v15M9 14.5h11.5" stroke="currentColor" stroke-width="1.6"/></svg>',
    devlog:
      '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 8l-4 4 4 4M17 8l4 4-4 4M14 5l-4 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    bulb: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>',
    plus: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>',
    copy: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="8" y="8" width="11" height="12" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M5 15V5.5A1.5 1.5 0 0 1 6.5 4H15" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>',
    send: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    stop: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="7" y="7" width="10" height="10" rx="1.5" fill="currentColor"/></svg>',
    folder:
      '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3.5 6.5h6l2 2h9v10h-17z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    file: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6.5 3.5h7l4 4v13h-11z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
  };

  // A tiny Rust highlighter for the mockup code blocks.
  function rust(src) {
    const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
    return esc(src)
      .split('\n')
      .map((line) => {
        if (/^\s*\/\//.test(line)) return `<span class="tk-c">${line}</span>`;
        return line
          .replace(/(&quot;.*?&quot;|"[^"]*")/g, '<span class="tk-s">$1</span>')
          .replace(/\b(pub|fn|let|use|mut|impl|struct|return|if|else|match|for|in)\b/g, '<span class="tk-k">$1</span>')
          .replace(/\b([a-z_][a-z0-9_]*)(?=\()/g, '<span class="tk-f">$1</span>')
          .replace(/\b([A-Z][A-Za-z0-9]*)\b/g, '<span class="tk-t">$1</span>');
      })
      .join('\n');
  }

  const fixture = `// tests/fixtures/ledger.rs
pub fn seeded_store(dir: &Path) -> Store {
    let store = Store::open(dir).unwrap();
    store.append_operations(&seed_operations()).unwrap();
    store
}`;

  function controls() {
    return `
      <div class="ctl" role="group" aria-label="Model for this chat">
        <label class="ctl__item">
          <span class="ctl__label">Provider</span>
          <select class="select" aria-label="Provider profile">
            <option selected>Qwen4 35B-A3B (local)</option>
            <option>gpt-oss 20B</option>
            <option>Workstation llama</option>
          </select>
        </label>
        <button type="button" class="toggle toggle--on" aria-pressed="true" title="Thinking is on. Click to ask the model not to think.">
          <span class="toggle__icon">${icons.bulb}</span><span class="toggle__text">Thinking</span>
        </button>
        <label class="ctl__item">
          <span class="ctl__label">Reasoning</span>
          <select class="select" aria-label="Reasoning level">
            <option>Low (512 tokens)</option>
            <option>Medium (2,048 tokens)</option>
            <option selected>High (8,192 tokens)</option>
          </select>
        </label>
        <button type="button" class="btn btn--quiet ctl__new">${icons.plus}<span>New conversation</span></button>
      </div>`;
  }

  function copyBtn() {
    return `<button type="button" class="copy" aria-label="Copy reply">${icons.copy}<span>Copy</span></button>`;
  }

  function transcript(variant) {
    const compact = variant === 'compact';
    // `statusLine`: the live state sits on a line under the message, where
    // per-message timestamps go later (D-053, PB-065), instead of inline.
    const opts = window.CATALYSTA_OPTIONS || {};
    const early = compact
      ? ''
      : `
      <li class="m m--user"><div class="m__body">Rename <code>append_ops</code> to <code>append_operations</code> in the context store and keep the old name out of the public API.</div></li>
      <li class="m m--asst">
        <details class="thought"><summary>Thought</summary><div class="thought__body">The method is defined once in context/store.rs. Callers: pipeline.rs (2), compaction.rs (2). Nothing re-exports it.</div></details>
        <div class="reply md"><p>Renamed it in <code>context/store.rs</code> and updated the four call sites in <code>pipeline.rs</code> and <code>compaction.rs</code>. The crate builds; I haven't run the tests yet.</p></div>
        ${copyBtn()}
      </li>`;
    return `
    <ol class="tx" aria-label="Conversation">
      ${early}
      <li class="m m--note m--compacted" role="status">
        <span class="note__mark" aria-hidden="true"></span>
        <span class="note__text">Context compacted: 14 earlier items were summarized so the conversation fits the model's context window. Nothing was deleted.</span>
      </li>
      <li class="m m--user"><div class="m__body">Two tests in <code>ledger_store</code> fail now. What still uses the old name?</div></li>
      <li class="m m--asst">
        <details class="thought"><summary>Thought</summary><div class="thought__body">Searched for append_ops: no hits in src/. Two in tests/fixtures/ledger.rs, inside seeded_store, which both failing tests call.</div></details>
        <div class="reply md">
          <p>The test fixtures do. <code>seeded_store</code> in <code>tests/fixtures/ledger.rs</code> still calls <code>append_ops</code>, so the fixture no longer compiles and both tests that use it fail.</p>
          <pre class="code"><code>${rust(fixture)}</code></pre>
          <p>Change line 18 as above and both tests should pass.</p>
        </div>
        ${copyBtn()}
      </li>
      <li class="m m--user"><div class="m__body">Do it, then run the whole context suite.</div></li>
      <li class="m m--asst m--live" aria-live="polite">
        <details class="thought" open><summary>Thinking…</summary><div class="thought__body">Edit line 18 of the fixture. Then cargo test -p catalysta-core context, which covers store, pipeline, compaction, truncation and pressure. The soak test is separate and slow; leave it out unless asked</div></details>
        <div class="reply md"><p>Updated the fixture and started <code>cargo test -p catalysta-core context</code>. While it runs, I'll check whether${opts.statusLine ? '' : '<span class="cursor" aria-hidden="true"></span>'}</p></div>
        ${opts.statusLine ? '<div class="m__meta"><span class="m__live">Writing…</span></div>' : ''}
      </li>
    </ol>`;
  }

  // `icon`: Send and Cancel as icon-only buttons in the box (Tidewater, D-053).
  function composer(variant) {
    if (variant === 'icon') {
      return `
      <form class="composer composer--icon" data-state="streaming" onsubmit="return false">
        <textarea class="composer__input" rows="1" aria-label="Chat message" placeholder="Type a message. Shift+Enter adds a line."></textarea>
        <button type="submit" class="composer__send" aria-label="Send message" title="Send (Enter)" disabled>${icons.send}</button>
        <button type="button" class="composer__cancel" aria-label="Cancel the reply" title="Cancel the reply">${icons.stop}</button>
      </form>`;
    }
    return `
      <form class="composer" onsubmit="return false">
        <textarea class="composer__input" rows="1" aria-label="Chat message" placeholder="Waiting for the reply. You can type the next message." ></textarea>
        <button type="button" class="btn composer__stop">${icons.stop}<span>Cancel</span></button>
      </form>`;
  }

  function profiles() {
    const rows = [
      ['Qwen4 35B-A3B (local)', 'http://127.0.0.1:8080/v1', 'qwen4-35b-a3b', true],
      ['gpt-oss 20B', 'http://localhost:1234/v1', 'openai/gpt-oss-20b', false],
      ['Workstation llama', 'http://192.168.1.40:8080/v1', 'qwen3-coder-30b', false],
    ];
    return `
    <ul class="plist" aria-label="Provider profiles">
      ${rows
        .map(
          ([name, url, model, sel], i) => `
        <li class="plist__item${sel ? ' plist__item--selected' : ''}${i === 0 ? ' plist__item--editing' : ''}">
          <label class="plist__pick"><input type="radio" name="provider" ${sel ? 'checked' : ''} aria-label="Use ${name}"></label>
          <div class="plist__meta">
            <span class="plist__name">${name}</span>
            <span class="plist__url">${url}</span>
            <span class="plist__model">${model}</span>
          </div>
          <div class="plist__actions">
            <button type="button" class="btn btn--quiet btn--small">Edit</button>
            <button type="button" class="btn btn--quiet btn--small">Delete</button>
          </div>
        </li>`,
        )
        .join('')}
    </ul>`;
  }

  function field(id, label, value, hint, extra) {
    return `
      <div class="field">
        <label for="${id}">${label}</label>
        <input id="${id}" class="input" value="${value}" ${extra || ''}>
        ${hint ? `<p class="hint">${hint}</p>` : ''}
      </div>`;
  }

  function slider(id, label, value, hint) {
    return `
      <div class="field field--range">
        <label for="${id}">${label} <output class="field__value">${value}%</output></label>
        <input id="${id}" type="range" min="0" max="100" value="${value}" class="range" style="--v:${value}%">
        <p class="hint">${hint}</p>
      </div>`;
  }

  function check(label, checked, hint, extra) {
    return `
      <div class="field field--check">
        <label class="check"><input type="checkbox" ${checked ? 'checked' : ''} ${extra || ''}><span>${label}</span></label>
        ${hint ? `<p class="hint">${hint}</p>` : ''}
      </div>`;
  }

  function editor() {
    return `
    <form class="peditor" onsubmit="return false" aria-label="Edit Qwen4 35B-A3B (local)">
      <fieldset class="group">
        <legend class="group__title">Connection</legend>
        ${field('p-name', 'Name', 'Qwen4 35B-A3B (local)')}
        ${field('p-url', 'Base URL', 'http://127.0.0.1:8080/v1', 'Any OpenAI-compatible server. Local servers usually end in /v1.')}
        ${field('p-model', 'Model id', 'qwen4-35b-a3b')}
        ${field('p-key', 'API key (optional)', '', 'Not needed for this server. A key is kept in the Windows credential store and never shown again.', 'type="password" placeholder="No key stored"')}
      </fieldset>
      <fieldset class="group">
        <legend class="group__title">Limits</legend>
        <div class="row">
          ${field('p-timeout', 'Request timeout (ms)', '120000', '', 'inputmode="numeric"')}
          ${field('p-start', 'Response start timeout (seconds)', '300', '', 'inputmode="numeric"')}
        </div>
        <div class="row">
          ${field('p-window', 'Context window (tokens)', '40960', 'Reported by the server.', 'inputmode="numeric"')}
          ${field('p-max', 'Max output tokens (optional)', '', '', 'inputmode="numeric" placeholder="No limit"')}
        </div>
      </fieldset>
      <fieldset class="group">
        <legend class="group__title">Context budget</legend>
        ${slider('p-safety', 'Safety margin before compaction', 10, 'Share of the context window, after the reply reserve, kept free as a buffer. A request that would cut into it is compacted first. Default 10%.')}
        ${slider('p-uncal', 'Token estimate allowance before calibration', 25, 'Raises estimates until the server reports real token counts. Calibrated for this profile, so it no longer applies. Default 25%.')}
        <p class="notice notice--warning" role="status">At High reasoning, 8,192 tokens are kept free for the model's thinking, which leaves 29,491 tokens for input. Old tool output will be trimmed sooner.</p>
      </fieldset>
      <fieldset class="group">
        <legend class="group__title">Capabilities</legend>
        <div class="checks">
          ${check('Model list', true)}
          ${check('Context window metadata', true)}
          ${check('Usage statistics', true)}
          ${check('Tool calls', true)}
        </div>
      </fieldset>
      <fieldset class="group">
        <legend class="group__title">Thinking</legend>
        ${check('Can think', true, 'Detected from a reply on Dec 11, 2026. <button type="button" class="linkbtn">Detect automatically</button>')}
        ${check('Has reasoning levels', true, 'Tick if the model honors <code>reasoning_effort</code>. Catalysta cannot detect this, because servers accept the setting even when the model ignores it.')}
      </fieldset>
      <div class="peditor__actions">
        <button type="submit" class="btn btn--primary">Save profile</button>
        <button type="button" class="btn btn--quiet">Cancel</button>
      </div>
    </form>`;
  }

  function explorer() {
    const tree = [
      [0, 'folder', 'crates', true],
      [1, 'folder', 'catalysta-core', true],
      [2, 'folder', 'src/context', true],
      [3, 'file', 'compaction.rs'],
      [3, 'file', 'pipeline.rs'],
      [3, 'file', 'pressure.rs'],
      [3, 'file', 'store.rs', false, true],
      [3, 'file', 'truncation.rs'],
      [2, 'folder', 'tests', true],
      [3, 'file', 'fixtures/ledger.rs', false, false, true],
      [3, 'file', 'context_soak.rs'],
      [1, 'folder', 'catalysta-exp'],
      [0, 'folder', 'apps'],
      [0, 'folder', 'docs'],
      [0, 'file', 'Cargo.toml'],
    ];
    return `
    <ul class="tree" aria-label="Files">
      ${tree
        .map(
          ([d, kind, name, open, active, changed]) =>
            `<li class="tree__row${active ? ' tree__row--active' : ''}${changed ? ' tree__row--changed' : ''}" style="--d:${d}">${icons[kind]}<span>${name}</span>${changed ? '<span class="tree__badge" title="Changed by the agent">M</span>' : ''}</li>`,
        )
        .join('')}
    </ul>`;
  }

  const storeSrc = `impl Store {
    /// Appends operations in one transaction.
    pub fn append_operations(&self, ops: &[Operation]) -> Result<u64> {
        let mut tx = self.db.begin()?;
        for op in ops {
            tx.insert(op)?;
        }
        tx.commit()
    }
}`;

  function editorPane() {
    const lines = rust(storeSrc).split('\n');
    return `
    <div class="code code--editor" aria-label="store.rs">
      ${lines.map((l, i) => `<div class="code__line"><span class="code__n">${i + 41}</span><span class="code__src">${l || ' '}</span></div>`).join('')}
    </div>`;
  }

  function terminal() {
    return `<pre class="term"><span class="term__cmd">cargo test -p catalysta-core context</span>
   Compiling catalysta-core v0.6.0
    Finished test profile in 14.2s
running 128 tests
test context::store::appends_operations_atomically ... ok
test context::compaction::rolls_back_when_trial_overflows ... ok
test ledger_store::seeded_store_round_trips ... <span class="term__ok">ok</span>
test ledger_store::reopens_after_append ... <span class="term__ok">ok</span></pre>`;
  }

  const slots = {
    controls,
    transcript,
    composer,
    profiles,
    editor,
    explorer,
    editorPane,
    terminal,
  };

  function mount(root) {
    (root || document).querySelectorAll('[data-slot]').forEach((el) => {
      const make = slots[el.dataset.slot];
      if (make) el.innerHTML = make(el.dataset.variant);
    });
    (root || document).querySelectorAll('[data-icon]').forEach((el) => {
      el.innerHTML = icons[el.dataset.icon] || '';
    });
  }

  window.CATALYSTA = { ctx, icons, fmt, mount, rust };
})();
