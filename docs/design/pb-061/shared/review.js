// Review controls shared by the PB-061 concept mockups.
//
// Not part of any design: a small floating bar to switch light/dark and to see
// the concept at the window's minimum size (800 x 600) or its default size
// (1280 x 800). Screen switching uses each concept's own navigation rail
// (elements with `data-go`). State lives in the URL hash, for example
// `#screen=settings&theme=dark&size=min`, so the index can link straight to a view.
(function () {
  'use strict';

  const state = { screen: 'chat', theme: 'light', size: 'fill' };
  const sizes = {
    fill: null,
    min: [800, 600],
    default: [1280, 800],
  };

  function readHash() {
    const params = new URLSearchParams(location.hash.slice(1));
    for (const key of Object.keys(state)) {
      if (params.get(key)) state[key] = params.get(key);
    }
  }

  function writeHash() {
    history.replaceState(null, '', `#${new URLSearchParams(state).toString()}`);
  }

  function apply() {
    const root = document.documentElement;
    root.dataset.theme = state.theme;
    const app = document.querySelector('.app');
    if (app) app.dataset.screen = state.screen;
    document.querySelectorAll('[data-screen-id]').forEach((el) => {
      el.hidden = el.dataset.screenId !== state.screen;
    });
    document.querySelectorAll('[data-go]').forEach((el) => {
      if (el.dataset.go === state.screen) el.setAttribute('aria-current', 'page');
      else el.removeAttribute('aria-current');
    });
    const frame = document.querySelector('.frame');
    const size = sizes[state.size];
    if (frame) {
      frame.classList.toggle('frame--sized', Boolean(size));
      frame.style.width = size ? `${size[0]}px` : '';
      frame.style.height = size ? `${size[1]}px` : '';
    }
    document.querySelectorAll('.review [data-set]').forEach((btn) => {
      const [key, value] = btn.dataset.set.split('=');
      btn.setAttribute('aria-pressed', String(state[key] === value));
    });
    writeHash();
  }

  function bar() {
    const el = document.createElement('div');
    el.className = 'review';
    el.setAttribute('role', 'toolbar');
    el.setAttribute('aria-label', 'Review controls (not part of the design)');
    el.innerHTML = `
      <a class="review__back" href="index.html">All concepts</a>
      <span class="review__group">
        <button type="button" data-set="theme=light">Light</button>
        <button type="button" data-set="theme=dark">Dark</button>
      </span>
      <span class="review__group">
        <button type="button" data-set="size=fill">Fill</button>
        <button type="button" data-set="size=default">1280 × 800</button>
        <button type="button" data-set="size=min">800 × 600</button>
      </span>`;
    el.addEventListener('click', (e) => {
      const btn = e.target.closest('[data-set]');
      if (!btn) return;
      const [key, value] = btn.dataset.set.split('=');
      state[key] = value;
      apply();
    });
    document.body.appendChild(el);
  }

  document.addEventListener('click', (e) => {
    const go = e.target.closest('[data-go]');
    if (!go) return;
    e.preventDefault();
    state.screen = go.dataset.go;
    apply();
  });

  document.addEventListener('DOMContentLoaded', () => {
    readHash();
    if (window.CATALYSTA) window.CATALYSTA.mount();
    if (typeof window.drawConcept === 'function') window.drawConcept(window.CATALYSTA);
    bar();
    apply();
    // Keep the live transcript scrolled to its newest message, as the app does.
    document.querySelectorAll('.tx').forEach((tx) => {
      const scroller = tx.closest('.scroll') || tx;
      scroller.scrollTop = scroller.scrollHeight;
    });
  });
  window.addEventListener('hashchange', () => {
    readHash();
    apply();
  });
})();
