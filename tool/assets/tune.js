// The shimmer tuning panel: in the owner's private preview only, never in
// the published site. Every shimmer setting (the --shimmer-* design values in
// style.css) can be changed here and felt at once; the choice is kept from
// page to page in this browser, and "Show the settings" gives the exact lines
// to put in style.css.
(function () {
  'use strict';
  var doc = document;
  var root = doc.documentElement;
  var KEY = 'shimmer-tuning';
  var OCCASIONS = [
    ['arrival', 'When a page opens'],
    ['first-view', 'Further down, first time in view'],
    ['theme', 'When the theme changes'],
    ['fold', 'When something opens or closes'],
    ['tap', 'When text is tapped']
  ];
  var SCOPES = [
    ['all', 'Everything'],
    ['label tag title address', 'Labels, tags, titles, addresses'],
    ['label tag address', 'Labels, tags, addresses'],
    ['title', 'Titles only'],
    ['none', 'Nothing']
  ];
  var RANGES = [
    ['settle-from', 'First characters settle after', 0, 600, 10, 'ms'],
    ['settle-by', 'Every character settled by', 100, 2000, 10, 'ms'],
    ['rate', 'Time between changes', 8, 200, 4, 'ms'],
    ['slice', 'Most work at a time (slower phones)', 1, 30, 1, 'ms'],
    ['small-slower', 'Small text settles slower by', 0, 200, 10, '%'],
    ['size-full', 'Text this size or larger is not slowed', 12, 48, 1, 'px'],
    ['width-match', 'Stand-ins may differ in width by', 0, 300, 5, '%']
  ];
  var CHOICES = [
    ['enabled', 'Shimmer', [['on', 'On'], ['off', 'Off']]],
    ['order', 'Order of settling', [['random', 'Random'], ['reading', 'Left to right']]],
    ['glyphs', 'Characters shown', [['same', 'Same kind (a letter for a letter)'], ['mixed', 'Mixed, with symbols'], ['none', 'The real ones (to check nothing moves)']]]
  ];

  // What was kept in this browser is checked before it is used (decision
  // 0044): only the settings the panel knows, only short text, nothing that
  // could close the style rule. site.js checks every value again.
  var NAMES = CHOICES.map(function (c) { return c[0]; })
    .concat(RANGES.map(function (r) { return r[0]; }), OCCASIONS.map(function (o) { return 'on-' + o[0]; }), ['max-characters', 'symbols']);
  function load() {
    var out = {};
    try {
      var v = JSON.parse(localStorage.getItem(KEY));
      if (v && typeof v === 'object' && !Array.isArray(v)) {
        NAMES.forEach(function (k) {
          var x = Object.prototype.hasOwnProperty.call(v, k) ? v[k] : null;
          if (typeof x === 'string' && x.length <= 80 && !/[;{}<]/.test(x.replace(/^"[^"]*"$/, ''))) out[k] = x;
        });
      }
    } catch (e) {}
    return out;
  }
  function save(v) { try { localStorage.setItem(KEY, JSON.stringify(v)); } catch (e) {} }
  var tuned = load();
  function apply() { Object.keys(tuned).forEach(function (k) { root.style.setProperty('--shimmer-' + k, tuned[k]); }); }
  apply();

  function current(k) { return getComputedStyle(root).getPropertyValue('--shimmer-' + k).trim(); }
  function set(k, v) { tuned[k] = v; save(tuned); root.style.setProperty('--shimmer-' + k, v); }
  function el(tag, props, kids) {
    var e = doc.createElement(tag);
    Object.keys(props || {}).forEach(function (p) { if (p === 'text') e.textContent = props[p]; else e.setAttribute(p, props[p]); });
    (kids || []).forEach(function (c) { e.appendChild(c); });
    return e;
  }
  function select(k, label, options) {
    var s = el('select', { name: k });
    options.forEach(function (o) { s.appendChild(el('option', { value: o[0], text: o[1] })); });
    s.value = current(k);
    if (s.value !== current(k)) s.appendChild(el('option', { value: current(k), text: current(k) })), (s.value = current(k));
    s.addEventListener('change', function () { set(k, s.value); });
    return el('label', {}, [el('span', { text: label }), s]);
  }
  function range(r) {
    var k = r[0];
    var out = el('span', { text: '' });
    var i = el('input', { type: 'range', name: k, min: r[2], max: r[3], step: r[4] });
    i.value = parseFloat(current(k)) || r[2];
    function show() { out.textContent = r[1] + ': ' + i.value + ' ' + r[5]; }
    show();
    i.addEventListener('input', function () { set(k, i.value + r[5]); show(); });
    return el('label', {}, [out, i]);
  }

  function build() {
    var body = el('div', { class: 'tune-body', id: 'tune-body', hidden: '' });
    var intro = el('p', { text: 'Shimmer settings. Changes apply at once and are kept in this browser. Nothing here reaches the site until the lines are put in style.css.' });
    body.appendChild(intro);
    CHOICES.forEach(function (c) { body.appendChild(select(c[0], c[1], c[2])); });
    RANGES.forEach(function (r) { body.appendChild(range(r)); });
    OCCASIONS.forEach(function (o) { body.appendChild(select('on-' + o[0], o[1], SCOPES)); });
    // The symbols mixed in with letters ("Mixed"): typed plainly here, kept
    // as a quoted string. Letters, digits and spaces are left out by site.js;
    // if nothing usable is left, it uses the default palette.
    var sym = el('input', { type: 'text', name: 'symbols', spellcheck: 'false', autocomplete: 'off', maxlength: '40' });
    sym.value = current('symbols').replace(/^(["'])(.*)\1$/, '$2').replace(/\\(.)/g, '$1');
    sym.addEventListener('change', function () {
      set('symbols', '"' + sym.value.replace(/\\/g, '\\\\').replace(/"/g, '\\"') + '"');
    });
    body.appendChild(el('label', {}, [el('span', { text: 'Symbols mixed in (with "Mixed")' }), sym]));
    var max = el('input', { type: 'number', name: 'max-characters', min: '0', max: '20000', step: '100' });
    max.value = parseInt(current('max-characters'), 10) || 4000;
    max.addEventListener('change', function () { set('max-characters', String(parseInt(max.value, 10) || 4000)); });
    body.appendChild(el('label', {}, [el('span', { text: 'Most characters at once' }), max]));
    var replay = el('button', { type: 'button', text: 'Replay the opening' });
    replay.addEventListener('click', function () { doc.dispatchEvent(new CustomEvent('shimmer:replay', { detail: { occasion: 'arrival' } })); });
    var reset = el('button', { type: 'button', text: 'Reset to defaults' });
    reset.addEventListener('click', function () {
      Object.keys(tuned).forEach(function (k) { root.style.removeProperty('--shimmer-' + k); });
      tuned = {}; save(tuned); location.reload();
    });
    var showBtn = el('button', { type: 'button', text: 'Show the settings' });
    var out = el('textarea', { readonly: '', 'aria-label': 'The settings, as lines for style.css', hidden: '' });
    showBtn.addEventListener('click', function () {
      var names = ['enabled', 'settle-from', 'settle-by', 'rate', 'order', 'glyphs', 'symbols', 'max-characters', 'slice', 'small-slower', 'size-full', 'width-match'].concat(OCCASIONS.map(function (o) { return 'on-' + o[0]; }));
      out.value = names.map(function (k) { return '--shimmer-' + k + ':' + current(k) + ';'; }).join('\n');
      out.hidden = false;
      out.select();
    });
    body.appendChild(el('div', { class: 'tune-row' }, [replay, reset, showBtn]));
    body.appendChild(out);
    var open = el('button', { type: 'button', 'aria-expanded': 'false', 'aria-controls': 'tune-body', text: 'Tune shimmer' });
    open.addEventListener('click', function () {
      var shut = body.hidden;
      body.hidden = !shut;
      open.setAttribute('aria-expanded', shut ? 'true' : 'false');
    });
    doc.body.appendChild(el('div', { class: 'tune', role: 'region', 'aria-label': 'Shimmer tuning (private preview only)' }, [body, open]));
  }
  if (doc.body) build(); else doc.addEventListener('DOMContentLoaded', build);
})();
