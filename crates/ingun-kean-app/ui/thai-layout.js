// ================================================================
// IngUn Kean — Thai distributed alignment (จัดกระจายแบบไทย) on screen
// ================================================================
// Microsoft Word lays out `thaiDistribute` by spreading the spare space of every line
// (except the last line of the paragraph) over all characters of the line. Browsers can
// only stretch the spaces between words (`text-align: justify`), and Thai lines have few
// spaces, so they end up with large holes; `text-justify: inter-character`, which would
// fix it, is not supported by Safari/WKWebView (macOS, iOS) or Chromium (Windows,
// Android, Linux webviews and Chrome).
//
// Thai line breaking is also not reliable in every webview: WebKitGTK (Linux) and
// WebKit in editable areas (macOS, where `-webkit-line-break: after-white-space` applies)
// can break in the middle of a word, even between a consonant and its vowel. So the
// script first marks every Thai word boundary with a zero-width space (U+200B), using the
// browser's own ICU word segmenter (Intl.Segmenter), and the stylesheet sets
// `word-break: keep-all`: lines then break only between words, the same on Windows,
// macOS, Linux, Android and in a browser. The marks are never saved (kean-doc.js strips
// them) and never copied.
//
// Then it measures where each line broke and wraps each line in a <span class="tdj"> with the
// letter-spacing that fills it, like Word does. The gap is added on top of any letter
// spacing the run already has (Word's w:spacing), so a line never grows past the slack
// that was measured and the browser keeps every line break where it was. The wrapping
// is display-only:
//   * the paragraph with the caret keeps its layout: clicking into text moves nothing,
//     and after typing the paragraph is laid out again once the typing pauses, with the
//     caret put back where it was;
//   * `ThaiLayout.clear()` removes every wrapper before saving or reading the document;
//   * if a wrapper would change where lines break, the paragraph is left as it was.
// It runs the same way in every webview (macOS, Windows, Linux, Android) and browser.

(function () {
  const SELECTOR = 'p[data-jc="thaiDistribute"], p[data-jc="distribute"], p.thai-dist';
  const WRAP_CLASS = 'tdj';
  const SKIP = '.doc-float-img, .doc-float-line, .doc-float-txbx, .doc-tab, img, sup, sub';
  const graphemes = (typeof Intl !== 'undefined' && Intl.Segmenter)
    ? new Intl.Segmenter('th', { granularity: 'grapheme' })
    : null;
  const words = (typeof Intl !== 'undefined' && Intl.Segmenter)
    ? new Intl.Segmenter('th', { granularity: 'word' })
    : null;
  const ZWSP = '\u200B';
  const THAI = /[\u0E00-\u0E7F]/;
  const HINT_SELECTOR = '.doc-page-inner p, .doc-page-inner h1, .doc-page-inner h2, .doc-page-inner h3, .doc-page-inner li';
  let composing = false;

  // Thai vowels and tone marks that belong to the character before them.
  const MARK = /[\u0E31\u0E33-\u0E3A\u0E47-\u0E4E\u0300-\u036F\u200B-\u200D]/;

  function splitGraphemes(text) {
    if (graphemes) return [...graphemes.segment(text)].map((s) => [s.index, s.index + s.segment.length]);
    const out = [];
    for (let i = 0; i < text.length; i++) {
      const c = text.charCodeAt(i);
      if (out.length && (MARK.test(text[i]) || (c >= 0xdc00 && c <= 0xdfff))) out[out.length - 1][1] = i + 1;
      else out.push([i, i + 1]);
    }
    return out;
  }

  function isDecorated(p) {
    return !!p.querySelector(`span.${WRAP_CLASS}`);
  }

  function unwrap(p) {
    const spans = p.querySelectorAll(`span.${WRAP_CLASS}`);
    if (!spans.length) return false;
    spans.forEach((s) => {
      const parent = s.parentNode;
      while (s.firstChild) parent.insertBefore(s.firstChild, s);
      parent.removeChild(s);
    });
    p.normalize();
    return true;
  }

  // Caret position as a character offset inside the paragraph, so it survives unwrap.
  function caretOffset(p) {
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount || !p.contains(sel.anchorNode)) return null;
    const r = document.createRange();
    r.selectNodeContents(p);
    const a = sel.getRangeAt(0);
    r.setEnd(a.startContainer, a.startOffset);
    const visible = (x) => x.replace(/\u200B/g, '').length;
    const start = visible(r.toString());
    r.setEnd(a.endContainer, a.endOffset);
    return [start, visible(r.toString())];
  }

  function restoreCaret(p, offs) {
    if (!offs) return;
    // Offsets count visible characters only (zero-width spaces are skipped).
    const find = (target) => {
      const w = document.createTreeWalker(p, NodeFilter.SHOW_TEXT);
      let n, seen = 0;
      while ((n = w.nextNode())) {
        for (let i = 0; i <= n.length; i++) {
          if (seen === target && (i === n.length || n.data[i] !== ZWSP)) return [n, i];
          if (i < n.length && n.data[i] !== ZWSP) seen++;
        }
      }
      return [p, p.childNodes.length];
    };
    const [sn, so] = find(offs[0]);
    const [en, eo] = find(offs[1]);
    const r = document.createRange();
    try {
      r.setStart(sn, so);
      r.setEnd(en, eo);
      const sel = window.getSelection();
      sel.removeAllRanges();
      sel.addRange(r);
    } catch { /* leave the caret where the browser put it */ }
  }

  function containsCaret(p) {
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount) return false;
    const r = sel.getRangeAt(0);
    try { return r.intersectsNode(p); } catch { return false; }
  }

  function textNodes(p) {
    const out = [];
    const w = document.createTreeWalker(p, NodeFilter.SHOW_TEXT, {
      acceptNode(n) {
        const el = n.parentElement;
        if (!el || el.closest(SKIP)) return NodeFilter.FILTER_REJECT;
        return n.data.length ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
      },
    });
    let n;
    while ((n = w.nextNode())) out.push(n);
    return out;
  }

  // Text offset inside the paragraph (over the text nodes we lay out) → [node, offset].
  // Wrapping text in spans never changes these offsets, so every wrapper can be located
  // again on the current DOM after the previous ones were added.
  function locate(p, pos, preferEnd) {
    let seen = 0;
    let last = null;
    for (const n of textNodes(p)) {
      const len = n.data.length;
      if (pos < seen + len || (preferEnd && pos === seen + len)) return [n, pos - seen];
      seen += len;
      last = n;
    }
    return last ? [last, last.data.length] : [null, 0];
  }

  // Measures every visible character and groups them into the lines the browser made.
  function measureLines(p) {
    const range = document.createRange();
    const lines = [];
    let line = null;
    let prev = null;
    let base = 0;
    for (const node of textNodes(p)) {
      for (const [s, e] of splitGraphemes(node.data)) {
        range.setStart(node, s);
        range.setEnd(node, e);
        const rects = range.getClientRects();
        if (!rects.length) continue;
        if (node.data.slice(s, e) === ZWSP) continue;
        // A vowel or tone mark can have its own small box: use the widest extent.
        let r = rects[0];
        let right = r.right;
        for (const x of rects) {
          if (x.right > right) right = x.right;
          if (x.width > r.width) r = x;
        }
        if (r.width === 0 && r.height === 0) continue;
        const ch = node.data.slice(s, e);
        if (ch === ZWSP) continue;
        const wrapped = prev && r.left < prev.left - 1 && r.top > prev.top + 1;
        if (!line || wrapped) {
          line = { items: [], brAfter: false };
          lines.push(line);
        }
        line.items.push({ node, g0: base + s, g1: base + e, right, space: /^\s+$/.test(ch) });
        prev = r;
      }
      base += node.data.length;
    }
    // A line that ends just before a <br> is the end of a "sub-paragraph": Word does not
    // stretch it under thaiDistribute.
    p.querySelectorAll('br').forEach((br) => {
      let target = null;
      for (const ln of lines) {
        const last = ln.items[ln.items.length - 1];
        if (last && (last.node.compareDocumentPosition(br) & Node.DOCUMENT_POSITION_FOLLOWING)) target = ln;
      }
      if (target) target.brAfter = true;
    });
    return lines;
  }

  // Marks Thai word boundaries with U+200B so the line can only break between words.
  // Returns true when the paragraph text changed.
  function hint(p) {
    if (!words) return false;
    const nodes = textNodes(p);
    if (!nodes.length) return false;
    const current = nodes.map((n) => n.data).join('');
    if (!THAI.test(current)) return false;
    const plain = current.replace(/\u200B/g, '');
    let wanted = '';
    let prevEnd = 0;
    for (const sg of words.segment(plain)) {
      if (sg.index > 0) {
        const a = plain[sg.index - 1];
        const b = plain[sg.index];
        if ((THAI.test(a) || THAI.test(b)) && !/\s/.test(a) && !/\s/.test(b)) wanted += ZWSP;
      }
      wanted += plain.slice(sg.index, sg.index + sg.segment.length);
      prevEnd = sg.index + sg.segment.length;
    }
    wanted += plain.slice(prevEnd);
    if (wanted === current) return false;
    const offs = containsCaret(p) ? caretOffset(p) : null;
    // Rewrite node by node: each text node keeps its own share of the characters, so
    // every run keeps its formatting.
    let wi = 0; // index into `wanted`
    for (const n of nodes) {
      const vis = n.data.replace(/\u200B/g, '').length;
      let out = '';
      let taken = 0;
      while (wi < wanted.length && taken < vis) {
        const c = wanted[wi++];
        out += c;
        if (c !== ZWSP) taken++;
      }
      // A boundary that falls between two text nodes is marked at the end of the first.
      while (vis > 0 && wi < wanted.length && wanted[wi] === ZWSP) out += wanted[wi++];
      if (n.data !== out) n.data = out;
    }
    if (offs) restoreCaret(p, offs);
    return true;
  }

  // Top of the character at text offset `g` (its first box).
  function topAt(p, g) {
    const [n, o] = locate(p, g, false);
    if (!n) return null;
    const r = document.createRange();
    r.setStart(n, o);
    r.setEnd(n, Math.min(o + 1, n.data.length));
    const rects = r.getClientRects();
    return rects.length ? rects[0].top : null;
  }

  function wrapLine(p, segs, spacingFor) {
    const made = [];
    // Last segment first, so earlier offsets stay valid while wrapping.
    for (const sg of segs.slice().sort((a, b) => b.g0 - a.g0)) {
      const [n0, o0] = locate(p, sg.g0, false);
      const [n1, o1] = locate(p, sg.g1, true);
      if (!n0 || n0 !== n1) continue;
      const r = document.createRange();
      r.setStart(n0, o0);
      r.setEnd(n1, o1);
      // letter-spacing replaces what the run already has (Word's w:spacing, often
      // negative in Thai forms), so the gap is added to it.
      const inherited = parseFloat(getComputedStyle(n0.parentElement).letterSpacing) || 0;
      const span = document.createElement('span');
      span.className = WRAP_CLASS;
      span.style.letterSpacing = `${(inherited + spacingFor()).toFixed(3)}px`;
      try {
        r.surroundContents(span);
        made.push(span);
      } catch { /* range crossed an element */ }
    }
    return made;
  }

  function unwrapSpans(spans) {
    const parents = new Set();
    spans.forEach((s) => {
      const parent = s.parentNode;
      if (!parent) return;
      while (s.firstChild) parent.insertBefore(s.firstChild, s);
      parent.removeChild(s);
      parents.add(parent);
    });
    parents.forEach((x) => x.normalize());
  }

  function decorate(p) {
    const lines = measureLines(p);
    if (lines.length < 1) return;
    const distributeLast = p.dataset.jc === 'distribute';
    const box = p.getBoundingClientRect();
    if (!box.width || !p.offsetWidth) return;
    const scale = box.width / p.offsetWidth; // zoom / transforms
    const cs = getComputedStyle(p);
    const rightEdge = box.right - ((parseFloat(cs.paddingRight) || 0) + (parseFloat(cs.borderRightWidth) || 0)) * scale;
    const heightBefore = p.offsetHeight;

    const plans = [];
    lines.forEach((ln, idx) => {
      const isLast = idx === lines.length - 1;
      if ((isLast && !distributeLast) || ln.brAfter) return;
      const items = ln.items.slice();
      while (items.length && items[items.length - 1].space) items.pop();
      if (items.length < 2) return;
      const slackPx = (rightEdge - items[items.length - 1].right) / scale;
      if (slackPx <= 0.5) return;
      const perGap = slackPx / (items.length - 1);
      // A huge gap means the line holds only a few characters next to something we do
      // not measure (a tab stop or picture); leave such a line alone.
      if (perGap > 40) return;
      // Spacing goes after every character except the last one of the line, in one
      // wrapper per text node.
      const segs = [];
      let seg = null;
      for (const it of items.slice(0, -1)) {
        if (seg && seg.node === it.node && seg.g1 === it.g0) seg.g1 = it.g1;
        else {
          seg = { node: it.node, g0: it.g0, g1: it.g1 };
          segs.push(seg);
        }
      }
      const next = lines[idx + 1];
      plans.push({
        segs,
        perGap,
        first: items[0].g0,
        last: items[items.length - 1].g0,
        nextFirst: next ? next.items[0].g0 : null,
      });
    });

    // Line by line, top to bottom. After stretching a line, its last character must still
    // be on the same line and the next line must still start where it did; otherwise the
    // browser measured the spacing differently (it can count some vowels separately), so
    // try a smaller fill, and give up on that line if even half does not fit.
    for (const pl of plans) {
      const top = topAt(p, pl.first);
      const nextTop = pl.nextFirst != null ? topAt(p, pl.nextFirst) : null;
      for (const factor of [0.98, 0.9, 0.75, 0.5]) {
        const spans = wrapLine(p, pl.segs, () => pl.perGap * factor);
        const ok = Math.abs((topAt(p, pl.last) ?? -999) - top) < 2
          && (nextTop == null || Math.abs((topAt(p, pl.nextFirst) ?? -999) - nextTop) < 2);
        if (ok) break;
        unwrapSpans(spans);
      }
    }
    if (p.offsetHeight !== heightBefore) {
      // Something still moved (fonts loading, rounding): keep the browser's own layout.
      unwrap(p);
    }
  }

  let timer = null;
  let observer = null;
  // While a finger is on the screen, or the user is selecting text, nothing is laid out
  // again: moving letters under a finger makes the selection handles jump around.
  let touching = 0;
  let touchEndTimer = null;
  let releaseAfterTouch = false;
  const selecting = () => {
    const sel = window.getSelection();
    return !!(sel && sel.rangeCount && !sel.isCollapsed);
  };
  const busy = () => touching > 0 || selecting() || document.documentElement.classList.contains('pinching');

  const ThaiLayout = {
    /** Re-lays out every Thai-distributed paragraph (except the one being edited). */
    refresh(root = document) {
      if (busy() || composing) { ThaiLayout.schedule(700); return; }
      // Word boundaries for line breaking, in every paragraph (hint keeps the caret).
      root.querySelectorAll(HINT_SELECTOR).forEach((p) => hint(p));
      // The paragraph with the caret is laid out like the others, as in Word: clicking
      // into text never changes how it looks. Its caret is put back afterwards.
      const sel = window.getSelection();
      let caretP = null;
      if (sel && sel.rangeCount) {
        const n = sel.anchorNode;
        const el = n && (n.nodeType === 1 ? n : n.parentElement);
        caretP = el && el.closest ? el.closest(SELECTOR) : null;
      }
      const offs = caretP ? caretOffset(caretP) : null;
      const ps = root.querySelectorAll(SELECTOR);
      // Undo first, measure all, then apply: one paragraph's change never affects another.
      ps.forEach((p) => unwrap(p));
      // Wrappers left in a paragraph that is no longer distributed (alignment changed).
      root.querySelectorAll(`.doc-page-inner span.${WRAP_CLASS}`).forEach((sp) => {
        const p = sp.closest(HINT_SELECTOR);
        if (p && !p.matches(SELECTOR)) unwrap(p);
      });
      ps.forEach((p) => decorate(p));
      if (caretP && offs && caretP.isConnected) restoreCaret(caretP, offs);
    },
    schedule(delay = 250) {
      clearTimeout(timer);
      timer = setTimeout(() => ThaiLayout.refresh(), delay);
    },
    /** Removes all display wrappers. Call before reading or saving the document. */
    clear(root = document) {
      root.querySelectorAll(SELECTOR).forEach((p) => unwrap(p));
    },
    /** Paragraph the caret entered: give it back its plain text. */
    release(p) {
      if (!p || !isDecorated(p)) return;
      const offs = caretOffset(p);
      unwrap(p);
      restoreCaret(p, offs);
    },
    install() {
      // With the script running, Thai-distributed paragraphs start from plain left
      // alignment and every line is filled over all its characters, as Word does,
      // instead of the browser's justify which only widens the few spaces.
      document.documentElement.classList.add('tdj-on');
      // Clicking or moving the caret changes nothing on the page (the paragraph keeps
      // its layout while you type in it); only typing lays the paragraph out again,
      // once you pause.
      document.addEventListener('touchstart', (e) => {
        touching = e.touches.length;
        clearTimeout(touchEndTimer);
      }, { passive: true, capture: true });
      const touchEnd = (e) => {
        touching = e.touches.length;
        if (touching) return;
        clearTimeout(touchEndTimer);
        // Android shows its selection handles a moment after the finger lifts.
        touchEndTimer = setTimeout(() => { releaseAfterTouch = false; }, 350);
      };
      document.addEventListener('touchend', touchEnd, { passive: true, capture: true });
      document.addEventListener('touchcancel', touchEnd, { passive: true, capture: true });
      document.addEventListener('input', () => ThaiLayout.schedule(450));
      document.addEventListener('compositionstart', () => { composing = true; });
      document.addEventListener('compositionend', () => { composing = false; ThaiLayout.schedule(400); });
      window.addEventListener('resize', () => ThaiLayout.schedule(200));
      document.addEventListener('copy', (e) => {
        // Never put display spans on the clipboard.
        const sel = window.getSelection();
        if (!sel || !sel.rangeCount) return;
        const div = document.createElement('div');
        div.appendChild(sel.getRangeAt(0).cloneContents());
        if (!div.querySelector(`span.${WRAP_CLASS}`) && !div.textContent.includes(ZWSP)) return;
        div.querySelectorAll(`span.${WRAP_CLASS}`).forEach((s) => s.replaceWith(...s.childNodes));
        const html = div.innerHTML.replace(/\u200B/g, '');
        e.clipboardData.setData('text/html', html);
        e.clipboardData.setData('text/plain', div.textContent.replace(/\u200B/g, ''));
        e.preventDefault();
      });
      if (document.fonts && document.fonts.ready) document.fonts.ready.then(() => ThaiLayout.schedule(50));
      const container = document.getElementById('pagesContainer');
      if (container && 'ResizeObserver' in window) {
        observer = new ResizeObserver(() => ThaiLayout.schedule(200));
        observer.observe(container);
      }
    },
    /** True when `family` is installed (canvas width test against generic fallbacks). */
    fontAvailable(family) {
      try {
        const c = document.createElement('canvas').getContext('2d');
        const sample = 'กขคงจฉ ทดสอบภาษาไทย abc 123';
        return ['monospace', 'serif'].some((g) => {
          c.font = `32px ${g}`;
          const base = c.measureText(sample).width;
          c.font = `32px "${family}", ${g}`;
          return Math.abs(c.measureText(sample).width - base) > 0.5;
        });
      } catch { return true; }
    },
  };

  window.ThaiLayout = ThaiLayout;
})();
