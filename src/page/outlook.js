(() => {
  'use strict';
  if (window.__m365Outlook) return;
  window.__m365Outlook = true;

  // The server only accepts a macOS user agent (see lib.rs); the page itself
  // should know it runs on Linux, or its shortcuts would want a Cmd key.
  const agent = navigator.userAgent.replace(/\(Macintosh[^)]*\)/, '(X11; Linux x86_64)');
  Object.defineProperty(Navigator.prototype, 'userAgent', { configurable: true, get: () => agent });
  Object.defineProperty(Navigator.prototype, 'appVersion', { configurable: true, get: () => agent.slice(8) });

  // ---- unread mail ---------------------------------------------------------
  // The folder pane is not drawn while the window is hidden, so the count comes
  // from Outlook's own data: the start-up document, then its push channel.
  const post = (n) => { try { webkit.messageHandlers.unread.postMessage(n); } catch {} };
  let last = -1;
  const report = (n) => { if (n !== last) { last = n; post(n); } };
  const find = (node, depth) => {
    if (!node || typeof node !== 'object' || depth > 12) return null;
    if (typeof node.UnreadCount === 'number' &&
        (node.DistinguishedFolderId === 'inbox' || String(node.id).startsWith('UnreadCountNotification')))
      return node.UnreadCount;
    for (const k in node) {
      const r = find(node[k], depth + 1);
      if (r !== null) return r;
    }
    return null;
  };
  const scan = (text) => {
    if (typeof text !== 'string' || !text.includes('UnreadCount')) return;
    if (!text.includes('"inbox"') && !text.includes('UnreadCountNotification')) return;
    for (const part of text.split('\u001e')) {
      try {
        const n = find(JSON.parse(part), 0);
        if (n !== null) return report(n);
      } catch {}
    }
  };
  const relevant = (url) => /startupdata|action=(GetFolder|FindFolder)/i.test(String(url));
  const realFetch = window.fetch;
  window.fetch = function (input) {
    const p = realFetch.apply(this, arguments);
    if (relevant(input?.url ?? input)) p.then((r) => r.clone().text()).then(scan).catch(() => {});
    return p;
  };
  const realOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    if (relevant(url)) this.addEventListener('load', () => {
      if (this.responseType === '' || this.responseType === 'text') scan(this.responseText);
    });
    return realOpen.apply(this, arguments);
  };
  window.WebSocket = class extends WebSocket {
    constructor(...args) {
      super(...args);
      this.addEventListener('message', (e) => scan(e.data));
    }
  };

  // ---- dark mail -----------------------------------------------------------
  // In dark mode Outlook rewrites the colours in a message, inline and
  // !important, onto its own greys (#292929 paper, white ink). Those neutrals
  // move onto the desktop's; coloured text stays as Outlook converted it.
  let ramp = null;
  const map = (value) => {
    const m = /^rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)$/.exec(value);
    if (!m || !ramp || m[4] === '0') return null;
    const c = [+m[1], +m[2], +m[3]];
    if (Math.max(...c) - Math.min(...c) > 12) return null;
    const t = Math.min(1, Math.max(0, ((c[0] + c[1] + c[2]) / 3 - 41) / 214));
    const out = ramp.bg.map((b, i) => Math.round(b + (ramp.fg[i] - b) * t)).join(', ');
    return m[4] ? `rgba(${out}, ${m[4]})` : `rgb(${out})`;
  };
  const seen = new WeakMap(); // element -> { property: [Outlook's value, ours] }
  const move = (el, prop, priority) => {
    const now = el.style.getPropertyValue(prop).trim();
    if (!now) return;
    let props = seen.get(el);
    if (!props) seen.set(el, (props = {}));
    const own = props[prop] && props[prop][1] === now ? props[prop][0] : now;
    const next = map(own) ?? own;
    props[prop] = [own, next];
    if (next !== now) {
      el.style.setProperty(prop, next, priority);
      props[prop][1] = el.style.getPropertyValue(prop).trim();
    }
  };
  const INK = '[data-ogsc],[data-ogac]', PAPER = '[data-ogsb],[data-ogab]', VARS = '[style*="--darkColor"]';
  let pending = false;
  const recolor = () => {
    pending = false;
    for (const el of document.querySelectorAll(INK)) move(el, 'color', 'important');
    for (const el of document.querySelectorAll(PAPER)) move(el, 'background-color', 'important');
    for (const el of document.querySelectorAll(VARS))
      for (const prop of [...el.style]) if (prop.startsWith('--darkColor')) move(el, prop, '');
  };
  const schedule = () => { if (!pending) { pending = true; requestAnimationFrame(recolor); } };
  window.__m365Ramp = (next) => { ramp = next; schedule(); };
  new MutationObserver((records) => {
    for (const r of records)
      if (r.type === 'childList' ? r.addedNodes.length : r.target.matches(`${INK},${PAPER},${VARS}`)) return schedule();
  }).observe(document, {
    childList: true, subtree: true, attributes: true,
    attributeFilter: ['style', 'data-ogsc', 'data-ogac', 'data-ogsb', 'data-ogab'],
  });
})();
