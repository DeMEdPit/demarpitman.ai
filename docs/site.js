// The site reads fully without this file. It adds four things: the theme
// (the sun and the moon above the name, decision 0062), opening the right folder for a link to something inside it,
// closing what was opened inside a folder when the folder closes, and the
// shimmer (decision 0036).
(function () {
  'use strict';
  var doc = document;
  var root = doc.documentElement;
  root.classList.add('js');

  function media(q) {
    return window.matchMedia ? window.matchMedia(q) : { matches: false };
  }
  var reduce = media('(prefers-reduced-motion: reduce)');

  // ---- Theme (decision 0062): dark unless the visitor picks daylight, and
  // the choice is remembered. The sun and the moon above the name are two
  // buttons; the current one is pressed. Switching changes only an
  // attribute, so nothing opened or scrolled moves.
  var signs = Array.prototype.slice.call(doc.querySelectorAll('.signs [data-theme-to]'));
  function current() { return root.getAttribute('data-theme') === 'light' ? 'light' : 'dark'; }
  function syncSigns() {
    signs.forEach(function (b) { b.setAttribute('aria-pressed', b.getAttribute('data-theme-to') === current() ? 'true' : 'false'); });
  }
  syncSigns();
  signs.forEach(function (b) {
    b.addEventListener('click', function () {
      var to = b.getAttribute('data-theme-to');
      if (to === current()) return;
      root.setAttribute('data-theme', to);
      try { localStorage.setItem('theme', to); } catch (e) {}
      syncSigns();
    });
  });

  // ---- A link to something inside a folded part opens the folds around it.
  // Opened directly or refreshed, the page lands on the place at once; a link
  // followed within the page glides there, as the stylesheet's smooth
  // scrolling does (and lands at once for a visitor who asks for less
  // motion) (0102).
  function openTo(e) {
    var id = decodeURIComponent(location.hash.slice(1));
    var target = id && doc.getElementById(id);
    if (!target) return;
    for (var n = target; n; n = n.parentElement) {
      if (n.tagName === 'DETAILS') n.open = true;
    }
    if (e && e.type === 'hashchange') { target.scrollIntoView(); return; }
    var html = doc.documentElement, was = html.style.scrollBehavior;
    html.style.scrollBehavior = 'auto';
    target.scrollIntoView();
    html.style.scrollBehavior = was;
  }
  openTo();
  window.addEventListener('hashchange', openTo);

  // ---- Closing a fold closes everything opened inside it, so it reopens
  // tidy. Works for any fold that holds others (folders and their works,
  // the Log and its earlier months). Several folds may stay open side by side.
  //
  // The folds inside are closed while they can still be seen, before the
  // fold around them closes, and measured there and then. Safari skips
  // measuring what is inside a closed fold, so a work closed out of sight
  // kept the height it had open: an empty space under its plus sign when
  // its folder opened again (decision 0038).
  function tidy(d) {
    var inner = d.querySelectorAll('details[open]');
    if (!inner.length) return;
    inner.forEach(function (x) { x.open = false; });
    void d.offsetHeight;
  }
  // A tap, click or key on the row of an open fold: about to close it.
  doc.addEventListener('click', function (e) {
    var s = e.target instanceof Element && e.target.closest('summary');
    var d = s && s.parentElement;
    if (d && d.tagName === 'DETAILS' && d.open && s === d.querySelector(':scope > summary')) tidy(d);
  }, true);
  // Any other way a fold closes.
  doc.addEventListener('toggle', function (e) {
    var d = e.target;
    if (d.tagName === 'DETAILS' && !d.open) tidy(d);
  }, true);

  // ---- Shimmer (decision 0036). Random characters flicker over the words
  // and settle, in about a third of a second. Each is painted exactly over
  // the real character it stands for, at the place the browser measured for
  // it, so no line is laid out again, nothing moves, and every line breaks
  // where it always does. Spaces and punctuation stay still.
  //
  // The real text never changes and stays in the page (only its ink is
  // hidden while it runs), so screen readers, copying and machines always
  // get the true words; the painted layer is hidden from screen readers.
  // Nothing runs when the device asks for less motion.
  //
  // Every setting is a named design value at the top of style.css
  // (--shimmer-*), read each time it runs: on or off, timing, order, glyphs,
  // a limit, and what shimmers on each occasion. Pieces of text are marked by
  // the components that make them (data-shimmer="label", "tag", "title",
  // "address"); "all" means every piece of text; data-shimmer="off" is never
  // touched. If anything goes wrong, every piece of text is shown again at
  // once, the shimmer stops for that page, and <html data-shimmer-error>
  // says why.
  var LOWER = 'abcdefghijklmnopqrstuvwxyz';
  var UPPER = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  var DIGIT = '0123456789';
  var HEX = '0123456789abcdef';
  var NEVER = '[data-shimmer="off"], .signs, .tune, svg, script, style, noscript, textarea, input, select';
  var jobs = [];
  var waiting = []; // pieces not measured yet, done a slice at a time
  var layer = null;
  var raf = 0;
  var pumping = 0;
  var broken = false;
  var seen = new WeakSet();
  var pendingChars = 0; // characters of the pieces waiting to start
  var gen = 0; // bumped when the shimmer is stopped, so nothing scheduled before restarts it

  // ---- Settings, from the stylesheet, each one checked (decision 0044).
  // A setting that is missing or cannot be read takes its default; a number
  // outside its range is brought inside it. The defaults are the
  // stylesheet's own (a test holds the two lists together).
  var DEFAULTS = {
    'enabled': 'on',
    'settle-from': '60ms',
    'settle-by': '420ms',
    'rate': '32ms',
    'order': 'reading',
    'glyphs': 'mixed',
    'symbols': '"+ / ="',
    'max-characters': '4000',
    'slice': '6ms',
    'size-full': '24px',
    'small-slower': '80%',
    'width-match': '15%',
    'on-arrival': 'all',
    'on-first-view': 'label tag title address',
    'on-theme': 'label tag title address',
    'on-fold': 'label tag title address',
    'on-tap': 'label tag title address'
  };
  var KINDS = ['label', 'tag', 'title', 'address'];
  var OCCASIONS = ['arrival', 'first-view', 'theme', 'fold', 'tap'];
  function reader() {
    var cs = getComputedStyle(root);
    return function (name) { return cs.getPropertyValue('--shimmer-' + name).trim(); };
  }
  function pick(raw, name, allowed) {
    var v = raw(name);
    return allowed.indexOf(v) >= 0 ? v : DEFAULTS[name];
  }
  // A number in the given unit ('ms', which also takes 's'; '%'; 'px'; or ''
  // for none), kept between lo and hi.
  function amount(raw, name, unit, lo, hi) {
    function parse(v) {
      var m = /^(-?\d*\.?\d+)(ms|s|%|px)?$/.exec(v);
      if (!m) return NaN;
      var n = parseFloat(m[1]);
      var u = m[2] || unit;
      if (unit === 'ms') return u === 's' ? n * 1000 : u === 'ms' ? n : NaN;
      return u === unit ? n : NaN;
    }
    var n = parse(raw(name));
    if (!isFinite(n)) n = parse(DEFAULTS[name]);
    return Math.min(hi, Math.max(lo, n));
  }
  // The symbols mixed in with letters (decision 0043): a quoted string of
  // ASCII punctuation; spaces separate them; letters, digits and anything
  // else are left out. If nothing usable is left, the default palette.
  function symbolsFrom(v) {
    if (!v) return '';
    var q = v.charAt(0);
    if (v.length >= 2 && (q === '"' || q === "'") && v.charAt(v.length - 1) === q) v = v.slice(1, -1);
    v = v.replace(/\\([0-9a-fA-F]{1,6})\s?|\\(.)/g, function (m, hex, ch) {
      if (!hex) return ch;
      var cp = parseInt(hex, 16);
      return cp <= 0x10FFFF ? String.fromCodePoint(cp) : '';
    });
    var out = '';
    Array.from(v).forEach(function (c) { if (/^[!-\/:-@\[-`{-~]$/.test(c) && out.indexOf(c) < 0) out += c; });
    return out.slice(0, 32);
  }
  // What shimmers on an occasion: kinds of text, "all" or "none". A value
  // with any word it does not know takes the default.
  function scopeFrom(v) {
    var words = (v || '').split(/\s+/).filter(Boolean);
    if (!words.length || words.some(function (w) { return w !== 'all' && w !== 'none' && KINDS.indexOf(w) < 0; })) return null;
    return { all: words.indexOf('all') >= 0, kinds: words.filter(function (w) { return KINDS.indexOf(w) >= 0; }) };
  }
  function scope(name) {
    if (OCCASIONS.indexOf(name) < 0) return { all: false, kinds: [] };
    return scopeFrom(reader()('on-' + name)) || scopeFrom(DEFAULTS['on-' + name]);
  }
  function settings() {
    var raw = reader();
    var from = amount(raw, 'settle-from', 'ms', 0, 3000);
    var by = Math.max(amount(raw, 'settle-by', 'ms', 50, 6000), from);
    return {
      // Off by the stylesheet, by the visitor's own choice (data-motion), or
      // because the device asks for less motion.
      on: pick(raw, 'enabled', ['on', 'off']) === 'on' && root.getAttribute('data-motion') !== 'off' && !reduce.matches && !broken,
      from: from,
      by: by,
      rate: amount(raw, 'rate', 'ms', 8, 1000),
      reading: pick(raw, 'order', ['reading', 'random']) === 'reading',
      glyphs: pick(raw, 'glyphs', ['mixed', 'same', 'none']),
      symbols: symbolsFrom(raw('symbols')) || symbolsFrom(DEFAULTS.symbols),
      max: Math.round(amount(raw, 'max-characters', '', 0, 20000)),
      slice: amount(raw, 'slice', 'ms', 1, 50),
      smaller: amount(raw, 'small-slower', '%', 0, 300) / 100,
      match: amount(raw, 'width-match', '%', 0, 500) / 100,
      full: amount(raw, 'size-full', 'px', 11, 96)
    };
  }

  // ---- Which pieces of text
  function never(el) { return !!el.closest(NEVER); }
  function shown(el) {
    for (var a = el; a; a = a.parentElement) {
      var d = a.parentElement;
      if (d && d.tagName === 'DETAILS' && !d.open && a.tagName !== 'SUMMARY') return false;
    }
    return el.checkVisibility ? el.checkVisibility({ visibilityProperty: true }) : true;
  }
  function inView(el) {
    if (!shown(el)) return false;
    var r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight;
  }
  // The pieces of text a scope covers inside `within`, outermost only.
  function pieces(sc, within) {
    var list = [];
    if (sc.all) {
      var got = new Set();
      var w = doc.createTreeWalker(within, NodeFilter.SHOW_TEXT);
      for (var n = w.nextNode(); n; n = w.nextNode()) {
        var p = n.parentElement;
        if (p && n.nodeValue.trim() && !got.has(p)) { got.add(p); list.push(p); }
      }
    } else if (sc.kinds.length) {
      var q = sc.kinds.map(function (k) { return '[data-shimmer="' + k + '"]'; }).join(',');
      list = Array.prototype.slice.call(within.querySelectorAll(q));
      if (within.matches && within.matches(q)) list.push(within);
    }
    var set = new Set(list);
    return list.filter(function (el) {
      if (never(el)) return false;
      for (var a = el.parentElement; a; a = a.parentElement) if (set.has(a)) return false;
      return true;
    });
  }

  // ---- Measuring: each character's place, from the real text
  function rand(s) { return s[Math.floor(Math.random() * s.length)]; }
  // The characters a character may flicker through: one of its own kind (a
  // letter for a letter, a digit for a digit), with symbols when "mixed".
  // With "none" it is painted exactly as in the normal case but shows its
  // real self: the way to check that nothing moves.
  function glyphsFor(c, hex, mode, symbols) {
    var set = hex && /[0-9a-fA-F]/.test(c) ? HEX
      : c >= 'a' && c <= 'z' ? LOWER
      : c >= 'A' && c <= 'Z' ? UPPER
      : c >= '0' && c <= '9' ? DIGIT : null;
    if (set && mode === 'mixed' && !hex) set = set + symbols;
    return set; // spaces, punctuation and other scripts stay still
  }
  // Of those, only the ones about as wide as the character itself, in its
  // own typeface, so a wide stand-in (an m for an i) does not run into the
  // next letter and a narrow one does not leave a gap (decision 0039). They
  // may differ by --shimmer-width-match; if fewer than two are that close
  // (even with the other case, for a letter), the two closest. Widths are
  // measured once per typeface and kept.
  var measurer = null;
  var widths = new Map();
  var matched = new Map();
  function widthOf(font, g) {
    var key = font + '\u0000' + g;
    var w = widths.get(key);
    if (w === undefined) {
      if (!measurer) measurer = doc.createElement('canvas').getContext('2d');
      if (measurer.font !== font) measurer.font = font;
      w = measurer.measureText(g).width;
      widths.set(key, w);
    }
    return w;
  }
  function sameWidth(set, c, cs, match) {
    var font = cs.fontStyle + ' ' + cs.fontWeight + ' ' + cs.fontSize + ' ' + cs.fontFamily;
    var tt = cs.textTransform;
    var key = [font, tt, set, c, match].join('\u0000');
    var out = matched.get(key);
    if (out) return out;
    var face = function (g) { return tt === 'uppercase' ? g.toUpperCase() : tt === 'lowercase' ? g.toLowerCase() : g; };
    var own = widthOf(font, face(c));
    // Never the character itself: in left-to-right order, a letter showing
    // its real self before its turn looks as if it settled out of order
    // (decision 0040). The real character appears only when it settles.
    var measure = function (s) {
      return Array.from(s).filter(function (g) { return face(g) !== face(c); })
        .map(function (g) { return { g: g, d: Math.abs(widthOf(font, face(g)) - own) }; });
    };
    var close = function (xs) { return xs.filter(function (x) { return x.d <= match * own; }).map(function (x) { return x.g; }).join(''); };
    var near = measure(set);
    out = close(near);
    // A letter with too few of its own case that close (a capital I) may
    // also take letters of the other case (i, l); and the closest two are
    // then looked for in both cases too.
    if (out.length < 2 && /^[a-zA-Z]$/.test(c) && set !== HEX) {
      near = measure(set + (c === c.toUpperCase() ? LOWER : UPPER));
      out = close(near);
    }
    // So may a digit with too few digits that close: a proportional 1 is
    // far narrower than every other digit, so it may also take narrow
    // lowercase letters (f, r), as a capital I does (0039, 0089).
    if (out.length < 2 && /^[0-9]$/.test(c) && set !== HEX) {
      near = measure(set + LOWER);
      out = close(near);
    }
    if (out.length < 2) {
      out = near.sort(function (a, b) { return a.d - b.d; }).slice(0, 2).map(function (x) { return x.g; }).join('');
    }
    matched.set(key, out);
    return out;
  }
  // The boxes that clip a piece of text (words kept for screen readers only,
  // say): a character outside one of them is not on screen, so not painted.
  function clips(node, cache) {
    var out = [];
    for (var a = node.parentElement; a && a !== doc.body; a = a.parentElement) {
      var c = cache.get(a);
      if (c === undefined) {
        var cs = getComputedStyle(a);
        c = cs.overflowX !== 'visible' || cs.overflowY !== 'visible' || (cs.clipPath && cs.clipPath !== 'none') ? a.getBoundingClientRect() : null;
        cache.set(a, c);
      }
      if (c) out.push(c);
    }
    return out;
  }
  function inside(r, boxes) {
    for (var i = 0; i < boxes.length; i++) {
      var b = boxes[i];
      if (r.left < b.left - 0.5 || r.right > b.right + 0.5 || r.top < b.top - 0.5 || r.bottom > b.bottom + 0.5) return false;
    }
    return true;
  }
  // A character that never changes (punctuation) is painted with its
  // neighbours on the same line, laid out but not shown, so the typeface
  // shapes it exactly as in the text (a colon after a digit, say).
  function slots(el, cfg, cache) {
    var mode = cfg.glyphs;
    var out = [];
    var base = doc.body.getBoundingClientRect();
    var w = doc.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    var range = doc.createRange();
    for (var n = w.nextNode(); n; n = w.nextNode()) {
      var t = n.nodeValue;
      if (!t.trim() || never(n.parentElement) || !shown(n.parentElement)) continue;
      var cs = getComputedStyle(n.parentElement);
      var hex = !!n.parentElement.closest('[data-shimmer="address"]');
      var boxes = clips(n, cache);
      var chars = Array.from(t);
      var at = 0;
      var mine = [];
      for (var i = 0; i < chars.length; i++) {
        var c = chars[i];
        if (c.trim()) {
          range.setStart(n, at);
          range.setEnd(n, at + c.length);
          var rs = range.getClientRects();
          var r = rs.length ? rs[0] : null;
          if (r && r.width > 0 && r.height > 0 && inside(r, boxes)) {
            var set = glyphsFor(c, hex, mode, cfg.symbols);
            if (set && mode !== 'none') set = sameWidth(set, c, cs, cfg.match);
            mine.push({ i: i, c: c, set: set, still: mode === 'none', cs: cs, x: r.left - base.left, y: r.top - base.top, w: r.width, h: r.height });
          }
        }
        at += c.length;
      }
      mine.forEach(function (s, k) {
        if (s.set) return;
        var a = mine[k - 1], b = mine[k + 1];
        if (a && Math.abs(a.y - s.y) < 1) { s.pre = chars.slice(a.i, s.i).join(''); s.preX = a.x; }
        if (b && Math.abs(b.y - s.y) < 1) s.post = chars.slice(s.i + 1, b.i + 1).join('');
      });
      out = out.concat(mine);
    }
    return out;
  }

  // ---- Painting
  function paint(s) {
    var e = doc.createElement('span');
    var st = e.style;
    st.left = (s.pre ? s.preX : s.x) + 'px';
    st.top = s.y + 'px';
    if (!s.pre && !s.post) st.width = s.w + 'px';
    st.height = s.h + 'px';
    st.lineHeight = s.h + 'px';
    st.fontFamily = s.cs.fontFamily;
    st.fontSize = s.cs.fontSize;
    st.fontWeight = s.cs.fontWeight;
    st.fontStyle = s.cs.fontStyle;
    st.letterSpacing = s.cs.letterSpacing;
    st.textTransform = s.cs.textTransform;
    // The same font features as the real text, so each glyph is the same shape.
    st.fontFeatureSettings = s.cs.fontFeatureSettings;
    st.fontVariant = s.cs.fontVariant;
    st.color = s.cs.color;
    [[s.pre, true], [s.set && !s.still ? rand(s.set) : s.c, false], [s.post, true]].forEach(function (part) {
      if (!part[0]) return;
      if (!part[1]) { e.appendChild(doc.createTextNode(part[0])); return; }
      var p = doc.createElement('span');
      p.className = 'ctx';
      p.textContent = part[0];
      e.appendChild(p);
    });
    return e;
  }
  // While the real text's ink is hidden, its underlines keep their colour.
  function holdLines(el) {
    var held = [];
    [el].concat(Array.prototype.slice.call(el.querySelectorAll('*'))).forEach(function (x) {
      var cs = getComputedStyle(x);
      if (cs.textDecorationLine && cs.textDecorationLine !== 'none') {
        held.push([x, x.style.textDecorationColor]);
        x.style.textDecorationColor = cs.textDecorationColor;
      }
    });
    return held;
  }
  function finish(j) {
    j.spans.forEach(function (e) { e.remove(); });
    j.el.classList.remove('scr-on');
    j.held.forEach(function (h) { h[0].style.textDecorationColor = h[1]; });
  }
  function finishAll() {
    jobs.forEach(finish);
    jobs = [];
    waiting = [];
    pendingChars = 0;
    if (raf) { cancelAnimationFrame(raf); raf = 0; }
    if (pumping) { cancelAnimationFrame(pumping); pumping = 0; }
  }
  // Turned off (by a setting, the visitor's choice or the device asking for
  // less motion): everything running or waiting ends at once, and nothing
  // scheduled before now may start it again (decision 0044).
  function stopAll() {
    gen++;
    finishAll();
  }
  function recheck() { if (!settings().on) stopAll(); }
  // Something went wrong: show every piece of text, and stop for this page.
  function fail(e) {
    broken = true;
    try { finishAll(); } catch (x) {}
    doc.querySelectorAll('.scr-on').forEach(function (x) { x.classList.remove('scr-on'); });
    if (layer) layer.textContent = '';
    root.setAttribute('data-shimmer-error', String(e && e.message || e).slice(0, 200));
  }

  // Pieces are measured and started a slice at a time (--shimmer-slice), so
  // even a slow phone never pauses: on a fast one they all start together, on
  // a slow one they start top to bottom over a few frames.
  //
  // --shimmer-max-characters bounds all of it at once (decision 0044): the
  // characters shimmering now, plus those waiting to start, never exceed it.
  // A piece that would not fit is left as it is, readable, and is never
  // measured; the pieces after it may still fit.
  function activeChars() {
    var n = 0;
    jobs.forEach(function (j) { n += j.slots.length; });
    return n;
  }
  function estimate(el) { return el.textContent.replace(/\s+/g, '').length; }
  function run(list) {
    var cfg = settings();
    if (!cfg.on || !list.length) return;
    var room = cfg.max - activeChars() - pendingChars;
    list.forEach(function (el) {
      var n = estimate(el);
      if (!n || n > room) return;
      room -= n;
      pendingChars += n;
      waiting.push({ el: el, cfg: cfg, n: n });
    });
    if (waiting.length && !pumping) pump();
  }

  function pump() {
    pumping = 0;
    try {
      if (!layer || !layer.isConnected) {
        layer = doc.createElement('div');
        layer.className = 'scr-layer';
        layer.setAttribute('aria-hidden', 'true');
        doc.body.appendChild(layer);
      }
      var began = performance.now();
      var cache = new Map();
      var done = 0;
      // The limit in force now, not when a piece was queued: a lower limit
      // set meanwhile holds at once.
      var limit = settings().max;
      // At least one piece each time, so it always moves on; then stop once
      // this slice's time is used.
      while (waiting.length && !(done && performance.now() - began > waiting[0].cfg.slice)) {
        var w = waiting.shift();
        pendingChars -= w.n;
        start(w.el, w.cfg, cache, limit);
        done++;
      }
      if (waiting.length) pumping = requestAnimationFrame(pump);
      if (jobs.length && !raf) raf = requestAnimationFrame(tick);
    } catch (e) { fail(e); }
  }

  function start(el, cfg, cache, limit) {
    jobs = jobs.filter(function (j) {
      if (j.el === el || el.contains(j.el) || j.el.contains(el)) { finish(j); return false; }
      return true;
    });
    if (!shown(el)) return;
    var ss = slots(el, cfg, cache);
    // Nothing would change (only punctuation), or, measured, it no longer
    // fits what is running: leave it alone.
    if (!ss.some(function (s) { return s.set; }) || ss.length > limit - activeChars()) return;
    // Smaller text settles more slowly, so its shimmer is seen, not just a
    // blink: text at --shimmer-size-full or larger keeps the timing as set;
    // below it, the time grows, up to --shimmer-small-slower longer at 10px.
    var size = parseFloat(getComputedStyle(el).fontSize) || cfg.full;
    var stretch = 1 + cfg.smaller * Math.min(1, Math.max(0, (cfg.full - size) / (cfg.full - 10)));
    var from = cfg.from * stretch;
    var by = cfg.by * stretch;
    var t0 = performance.now();
    var changing = ss.filter(function (s) { return s.set; }).length;
    var k = 0;
    var frag = doc.createDocumentFragment();
    var spans = ss.map(function (s) {
      var share = cfg.reading ? (changing > 1 ? k / (changing - 1) : 0) : Math.random();
      if (s.set) k++;
      s.at = t0 + from + share * (by - from);
      s.done = false;
      var e = paint(s);
      frag.appendChild(e);
      return e;
    });
    layer.appendChild(frag);
    var held = holdLines(el);
    el.classList.add('scr-on');
    seen.add(el);
    var job = { el: el, slots: ss, spans: spans, held: held, last: t0, end: t0 + by + 150, rate: cfg.rate };
    jobs.push(job);
    // However the page is treated (a hidden tab, a busy device), nothing
    // stays hidden past its time.
    setTimeout(function () {
      if (jobs.indexOf(job) >= 0 && performance.now() >= job.end) { finish(job); jobs.splice(jobs.indexOf(job), 1); }
    }, by + 400);
  }

  function tick(t) {
    raf = 0;
    try {
      jobs = jobs.filter(function (j) {
        if (t >= j.end) { finish(j); return false; }
        if (t - j.last < j.rate) return true;
        j.last = t;
        var left = 0;
        for (var i = 0; i < j.slots.length; i++) {
          var s = j.slots[i];
          if (s.done) continue;
          var e = j.spans[i];
          var node = e.firstChild && e.firstChild.nodeType === 3 ? e.firstChild : null;
          if (t >= s.at) { s.done = true; if (node && s.set) node.nodeValue = s.c; }
          else { if (node && s.set && !s.still) node.nodeValue = rand(s.set); left++; }
        }
        if (!left) { finish(j); return false; }
        return true;
      });
      if (jobs.length) raf = requestAnimationFrame(tick);
    } catch (e) { fail(e); }
  }

  // ---- When it runs
  // Two frames on, unless the shimmer was stopped in between.
  function soon(fn) {
    var g = gen;
    requestAnimationFrame(function () { requestAnimationFrame(function () { if (g === gen) fn(); }); });
  }
  function arrive() {
    run(pieces(scope('arrival'), doc.body).filter(inView));
    // Further down: the first time each piece scrolls into view.
    if ('IntersectionObserver' in window) {
      var later = pieces(scope('first-view'), doc.body).filter(function (el) { return !seen.has(el) && !inView(el); });
      var io = new IntersectionObserver(function (es) {
        var now = [];
        es.forEach(function (e) {
          if (e.isIntersecting && shown(e.target)) { io.unobserve(e.target); if (!seen.has(e.target)) now.push(e.target); }
        });
        if (now.length) run(now);
      }, { threshold: 0.5 });
      later.forEach(function (el) { io.observe(el); });
    }
  }
  (doc.fonts && doc.fonts.ready ? doc.fonts.ready : Promise.resolve()).then(function () { soon(arrive); });
  // Arriving again from the back and forward buttons.
  window.addEventListener('pageshow', function (e) { if (e.persisted) soon(function () { run(pieces(scope('arrival'), doc.body).filter(inView)); }); });

  // The theme: switched by the sun or the moon.
  function themed() { finishAll(); soon(function () { run(pieces(scope('theme'), doc.body).filter(inView)); }); }
  new MutationObserver(themed).observe(root, { attributes: true, attributeFilter: ['data-theme'] });

  // A fold opening (what it reveals, and its own row) or closing (its row).
  doc.addEventListener('toggle', function (e) {
    var d = e.target;
    if (d.tagName !== 'DETAILS') return;
    finishAll();
    soon(function () {
      var sc = scope('fold');
      var s = d.querySelector(':scope > summary');
      var list = s ? pieces(sc, s) : [];
      if (d.open) Array.prototype.forEach.call(d.children, function (c) { if (c !== s) list = list.concat(pieces(sc, c)); });
      run(list.filter(inView));
    });
  }, true);

  // A tap on a piece of text that is not a link or a control.
  doc.addEventListener('click', function (e) {
    var sel = window.getSelection && window.getSelection();
    if (sel && !sel.isCollapsed) return;
    var x = e.target;
    if (!(x instanceof Element) || x.closest('a, button, summary, label, input, select, textarea')) return;
    var list = pieces(scope('tap'), doc.body);
    for (var n = x; n && n !== doc.body; n = n.parentElement) {
      if (list.indexOf(n) >= 0) { run([n]); return; }
    }
  });

  // Asked for by name (the tuning panel in the private preview uses this).
  doc.addEventListener('shimmer:replay', function (e) {
    finishAll();
    var occasion = e.detail && OCCASIONS.indexOf(e.detail.occasion) >= 0 ? e.detail.occasion : 'arrival';
    soon(function () { run(pieces(scope(occasion), doc.body).filter(inView)); });
  });

  // Turned off while running: by the device asking for less motion, by the
  // visitor's choice, or by a setting changed in place.
  if (reduce.addEventListener) reduce.addEventListener('change', recheck);
  else if (reduce.addListener) reduce.addListener(recheck);
  new MutationObserver(recheck).observe(root, { attributes: true, attributeFilter: ['style', 'data-motion'] });

  // Anything that moves the layout, a key press, or leaving ends it at once.
  window.addEventListener('resize', finishAll);
  doc.addEventListener('keydown', finishAll, true);
  doc.addEventListener('visibilitychange', function () { if (doc.hidden) finishAll(); });
  window.addEventListener('pagehide', finishAll);
})();
