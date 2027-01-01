// ================================================================
// IngUn Kean — document model bridge
// ================================================================
// 1. Engine: the same Rust code opens and saves Word files everywhere.
//    * In the desktop and Android apps (Tauri) it is called with `invoke`.
//    * In a browser (App on Web) it is called over HTTP on the IngUn server
//      (`POST /api/kean/<command>`), which links the same Rust crates.
// 2. Reading the editor back into a Word model (`KeanDoc.collect()`): blocks in page
//    order, every run with its own font, size, colour, bold/italic/underline, tabs,
//    line breaks and pictures, tables with merged cells, blank lines, and Word's exact
//    alignment (`data-jc`). Each paragraph, table and cell that came from the opened file
//    carries `data-src` / `data-cell` and a fingerprint taken when it was opened, so the
//    writer can copy Word's original XML for everything the user did not touch.

(function () {
  const tauriInvoke = window.__TAURI__?.core?.invoke;

  // ---------------------------------------------------------------- engine
  const API_BASE_KEY = 'ingun_kean_engine_base';
  let webEngineOk = null;

  function apiBase() {
    const configured = localStorage.getItem(API_BASE_KEY);
    if (configured) return configured.replace(/\/+$/, '');
    return location.protocol.startsWith('http') ? '' : null;
  }

  async function webAvailable() {
    if (webEngineOk !== null) return webEngineOk;
    const base = apiBase();
    if (base === null) return (webEngineOk = false);
    try {
      const r = await fetch(`${base}/api/kean/health`, { method: 'GET' });
      webEngineOk = r.ok;
    } catch {
      webEngineOk = false;
    }
    return webEngineOk;
  }

  const KeanEngine = {
    get isApp() { return !!tauriInvoke; },
    async available() { return !!tauriInvoke || (await webAvailable()); },
    /** Calls a Rust command in the app, or the same command on the IngUn server. */
    async call(cmd, args = {}) {
      if (tauriInvoke) return tauriInvoke(cmd, args);
      if (!(await webAvailable())) throw new Error('ไม่พบเครื่องมือประมวลผลเอกสาร (เปิดผ่านแอป หรือผ่านเว็บ IngUn Office)');
      const r = await fetch(`${apiBase()}/api/kean/${encodeURIComponent(cmd)}`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(args),
      });
      const text = await r.text();
      let data;
      try { data = JSON.parse(text); } catch { data = text; }
      if (!r.ok) throw new Error(typeof data === 'object' && data?.error ? data.error : String(data));
      return data;
    },
  };

  // ---------------------------------------------------------------- fingerprints
  // FNV-1a over the element's markup, taken without the display-only Thai spacing spans.
  // A picture's place and size in CSS pixels at 100%: left/top from its paragraph (as
  // the file's anchor counts them), width/height as shown.
  function ImageGeom(img) {
    const host = img.offsetParent || img.parentElement;
    const zoom = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--zoom')) || 1;
    let x = parseFloat(img.style.left);
    let y = parseFloat(img.style.top);
    if (isNaN(x) || isNaN(y) || !img.classList.contains('doc-float-img')) {
      const r = img.getBoundingClientRect();
      const h = (img.closest('p, h1, h2, h3, li, td') || host).getBoundingClientRect();
      x = (r.left - h.left) / zoom;
      y = (r.top - h.top) / zoom;
    }
    return { x: Math.round(x * 10) / 10, y: Math.round(y * 10) / 10, w: img.offsetWidth || img.width || 0, h: img.offsetHeight || img.height || 0 };
  }

  function fingerprint(el) {
    const clone = el.cloneNode(true);
    clone.querySelectorAll('span.tdj').forEach((s) => s.replaceWith(...s.childNodes));
    // Word-boundary marks added for line breaking (thai-layout.js) are not content.
    const w = document.createTreeWalker(clone, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) if (n.data.includes('\u200B')) n.data = n.data.replace(/\u200B/g, '');
    clone.normalize();
    // A paragraph's own fingerprint leaves its text boxes out: they are saved separately,
    // so moving or editing a box does not rewrite the paragraph around it.
    if (!clone.classList.contains('doc-float-txbx')) clone.querySelectorAll('.doc-float-txbx').forEach((b) => b.remove());
    clone.querySelectorAll('.tb-ui').forEach((x) => x.remove());
    for (const x of [clone, ...clone.querySelectorAll('*')]) {
      for (const a of ['data-sig', 'data-bsig', 'data-tsig', 'data-tbs', 'data-o', 'data-ok']) x.removeAttribute(a);
      x.classList?.remove('tb-selected', 'tb-host', 'img-selected');
      if (x.getAttribute('class') === '') x.removeAttribute('class');
    }
    const s = clone.outerHTML;
    let h = 0x811c9dc5;
    for (let i = 0; i < s.length; i++) {
      h ^= s.charCodeAt(i);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    return h.toString(16);
  }

  // ---------------------------------------------------------------- helpers
  const PX_TO_PT = 0.75;
  const BLOCK_TAGS = new Set(['P', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'DIV', 'LI', 'BLOCKQUOTE', 'PRE']);
  // Text boxes are saved on their own (boxesFrom), never as text of the paragraph.
  const DISPLAY_ONLY = '.doc-float-line, .doc-float-txbx, .doc-watermark, .doc-page-num, .tb-ui';

  const round1 = (v) => Math.round(v * 10) / 10;
  const halfPt = (px) => Math.round(px * PX_TO_PT * 2) / 2;

  function firstFamily(ff) {
    return (ff || '').split(',')[0].replace(/["']/g, '').trim() || 'TH SarabunPSK';
  }

  function cssColorToHex(c) {
    const m = /rgba?\(([^)]+)\)/.exec(c || '');
    if (!m) return /^#[0-9a-f]{6}$/i.test(c || '') ? c : null;
    const [r, g, b, a] = m[1].split(',').map((x) => parseFloat(x));
    if (a === 0) return null;
    return '#' + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');
  }

  function cssBorder(el, side) {
    const cs = getComputedStyle(el);
    const style = cs[`border${side}Style`];
    const width = parseFloat(cs[`border${side}Width`]) || 0;
    if (!style || style === 'none' || style === 'hidden' || width === 0) return 'none';
    return `${width}px ${style} ${cssColorToHex(cs[`border${side}Color`]) || '#000000'}`;
  }

  function alignOf(el, cs) {
    const jc = el.dataset?.jc;
    const map = { left: 'left', start: 'left', center: 'center', right: 'right', end: 'right', both: 'justify', justify: 'justify', thaiDistribute: 'thai_distribute', distribute: 'distribute' };
    if (jc && map[jc]) return map[jc];
    if (el.classList?.contains('thai-dist')) return 'thai_distribute';
    return map[cs.textAlign] || 'left';
  }

  function sameFormat(a, b) {
    const keys = ['bold', 'italic', 'underline', 'underline_dotted', 'strike', 'font_family', 'font_size', 'color', 'highlight', 'vert_align', 'letter_spacing_pt'];
    return keys.every((k) => (a[k] ?? null) === (b[k] ?? null));
  }

  function runFrom(el, text) {
    const cs = getComputedStyle(el);
    const deco = cs.textDecorationLine || cs.textDecoration || '';
    let underlineDotted = false;
    for (let n = el; n && !BLOCK_TAGS.has(n.tagName); n = n.parentElement) {
      if (getComputedStyle(n).borderBottomStyle === 'dotted') { underlineDotted = true; break; }
    }
    let highlight = null;
    for (let n = el; n && !BLOCK_TAGS.has(n.tagName) && n.tagName !== 'TD'; n = n.parentElement) {
      const bg = cssColorToHex(getComputedStyle(n).backgroundColor);
      if (bg) { highlight = bg; break; }
    }
    let ls = null;
    for (let n = el; n && !BLOCK_TAGS.has(n.tagName); n = n.parentElement) {
      if (n.classList?.contains('tdj')) continue; // display-only Thai spacing
      if (n.style?.letterSpacing) { ls = round1(parseFloat(getComputedStyle(n).letterSpacing) * PX_TO_PT) || null; break; }
    }
    const va = cs.verticalAlign;
    return {
      text,
      bold: parseInt(cs.fontWeight, 10) >= 600 || cs.fontWeight === 'bold',
      italic: cs.fontStyle === 'italic' || cs.fontStyle === 'oblique',
      underline: deco.includes('underline') && !underlineDotted,
      underline_dotted: underlineDotted,
      strike: deco.includes('line-through'),
      font_family: firstFamily(cs.fontFamily),
      font_size: halfPt(parseFloat(cs.fontSize) || 21.33),
      color: cssColorToHex(cs.color),
      highlight,
      vert_align: va === 'super' ? 'superscript' : va === 'sub' ? 'subscript' : null,
      letter_spacing_pt: ls,
      is_tab: false,
      is_break: false,
    };
  }

  function pushRun(runs, r) {
    const last = runs[runs.length - 1];
    if (last && !last.is_tab && !last.is_break && !last.image_data_url && !r.is_tab && !r.is_break && !r.image_data_url && sameFormat(last, r)) {
      last.text += r.text;
    } else {
      runs.push(r);
    }
  }

  // Inline content of a paragraph → runs.
  function collectRuns(container, keepFloating, imageEdits = null) {
    const runs = [];
    const walk = (node) => {
      for (const n of node.childNodes) {
        if (n.nodeType === Node.TEXT_NODE) {
          const t = n.data.replace(/\u200B/g, '');
          if (t) pushRun(runs, runFrom(n.parentElement, t));
          continue;
        }
        if (n.nodeType !== Node.ELEMENT_NODE) continue;
        const el = n;
        if (el.matches(DISPLAY_ONLY)) continue;
        if (el.tagName === 'BR') { pushRun(runs, { ...runFrom(el.parentElement, ''), is_break: true }); continue; }
        if (el.classList.contains('doc-tab')) {
          const r = { ...runFrom(el.parentElement, ''), is_tab: true };
          const bb = getComputedStyle(el).borderBottomStyle;
          r.underline_dotted = bb === 'dotted';
          r.underline = bb === 'solid';
          pushRun(runs, r);
          // Text typed into a tab placeholder (older documents) is kept after the tab.
          const typed = (el.textContent || '').replace(/[\u00A0\u200B]/g, '');
          if (typed) pushRun(runs, runFrom(el.parentElement, typed));
          continue;
        }
        if (el.tagName === 'IMG') {
          const src = el.getAttribute('src') || '';
          if (!src.startsWith('data:image/')) continue;
          const floating = el.classList.contains('doc-float-img');
          // How it sits with the text (image-tools.js sets data-wrap when changed).
          const wrap = el.dataset.wrap || (floating ? (getComputedStyle(el).zIndex === '0' ? 'behind' : 'front') : 'inline');
          const fromFile = el.dataset.img != null && el.dataset.img !== '' && !keepFloating;
          const touched = !!el.dataset.o; // image-tools.js keeps where it was when opened
          if (fromFile && touched && el.dataset.ok === 'float') {
            // A floating picture of the opened file: patched in its own XML.
            const g = ImageGeom(el);
            const o = el.dataset.o.split(',').map(Number);
            if (wrap === 'inline') {
              imageEdits?.push({ source: Number(el.dataset.img), remove: true });
            } else {
              imageEdits?.push({
                source: Number(el.dataset.img), x_px: g.x, y_px: g.y, w_px: g.w, h_px: g.h,
                orig: o, behind: wrap === 'behind', wrap: wrap === 'square' || wrap === 'topbottom' ? wrap : 'none',
              });
              continue;
            }
          } else if (floating && fromFile && !touched) {
            continue; // the original file keeps its own
          }
          if (floating && !keepFloating && !fromFile) { /* a new picture placed over an opened paragraph */ }
          const g = ImageGeom(el);
          const anchored = wrap !== 'inline';
          pushRun(runs, {
            text: '',
            image_data_url: src,
            image_width_px: g.w || null,
            image_height_px: g.h || null,
            image_floating: anchored,
            image_offset_x_px: anchored ? g.x : null,
            image_offset_y_px: anchored ? g.y : null,
            image_behind_doc: wrap === 'behind',
            image_wrap: wrap === 'square' || wrap === 'topbottom' ? wrap : null,
          });
          continue;
        }
        if (el.tagName === 'TABLE') continue; // tables inside paragraphs are not valid in Word
        walk(el);
      }
    };
    walk(container);
    return runs;
  }

  function paragraphFrom(el, idx, opts = {}) {
    const cs = getComputedStyle(el);
    const keepFloating = !el.dataset?.src;
    const imageEdits = [];
    const runs = collectRuns(el, keepFloating, imageEdits);
    let text = runs.map((r) => (r.is_tab ? '\t' : r.is_break ? '\n' : r.text)).join('');
    // "&nbsp;" is how the renderer keeps an empty line visible.
    if (text.replace(/\u00A0/g, '').trim() === '' && !runs.some((r) => r.image_data_url)) {
      text = '';
      runs.length = 0;
    }
    runs.forEach((r) => { if (r.text) r.text = r.text.replace(/\u00A0/g, ' '); });
    text = text.replace(/\u00A0/g, ' ');
    const fs = parseFloat(cs.fontSize) || 21.33;
    const lh = parseFloat(cs.lineHeight);
    const prefix = opts.prefix || '';
    if (prefix) runs.unshift({ ...runFrom(el, prefix) });
    const src = el.dataset?.src;
    return {
      id: `p${idx}`,
      text: prefix + text,
      style: {
        font_family: firstFamily(cs.fontFamily),
        font_size: halfPt(fs),
        color: cssColorToHex(cs.color) || '#000000',
        bold: parseInt(cs.fontWeight, 10) >= 600,
        italic: cs.fontStyle === 'italic',
        underline: false,
        align: alignOf(el, cs),
        line_height: isNaN(lh) ? 1.08 : Math.round((lh / fs) * 100) / 100,
        space_before: round1((parseFloat(cs.marginTop) || 0) * PX_TO_PT),
        space_after: round1((parseFloat(cs.marginBottom) || 0) * PX_TO_PT),
        heading_level: el.tagName === 'H1' ? 1 : el.tagName === 'H2' ? 2 : 0,
      },
      indent_left_pt: round1((parseFloat(cs.paddingLeft) || 0) * PX_TO_PT + (opts.extraIndentPt || 0)),
      indent_right_pt: round1((parseFloat(cs.paddingRight) || 0) * PX_TO_PT),
      first_line_pt: round1((parseFloat(cs.textIndent) || 0) * PX_TO_PT),
      tab_stops: [],
      floating_boxes: opts.inBox ? [] : boxesFrom(el),
      deleted_boxes: opts.inBox ? [] : deletedBoxes(el),
      image_edits: imageEdits,
      runs,
      page_break_before: el.dataset?.pbb === '1',
      source_index: src != null && src !== '' ? Number(src) : null,
      source_unchanged: src != null && el.dataset.sig === fingerprint(el),
    };
  }

  // ---------------------------------------------------------------- text boxes
  // Each box shown from the file carries `data-tb` (its place among the paragraph's text
  // boxes), `data-w`/`data-h` (its size in the file) and, per line, `data-tp`. A box the
  // user inserted has `data-new`. Only changed and new boxes are sent with content.

  /** Wraps text typed straight into a box into a line of its own. */
  function tidyBoxLines(box) {
    let run = [];
    const flush = (before) => {
      if (!run.length) return;
      if (run.some((n) => n.nodeType === Node.ELEMENT_NODE || n.data.trim())) {
        const s = document.createElement('span');
        s.style.display = 'block';
        box.insertBefore(s, before);
        run.forEach((n) => s.appendChild(n));
      }
      run = [];
    };
    for (const n of [...box.childNodes]) {
      const isLine = n.nodeType === Node.ELEMENT_NODE && (n.dataset.tp != null || ['P', 'DIV'].includes(n.tagName) || (n.tagName === 'SPAN' && n.style.display === 'block'));
      if (n.nodeType === Node.ELEMENT_NODE && n.matches('.tb-ui')) continue;
      if (isLine) { flush(n); continue; }
      if (n.nodeType === Node.TEXT_NODE || n.nodeType === Node.ELEMENT_NODE) run.push(n);
    }
    flush(null);
  }

  function boxParagraphs(box) {
    tidyBoxLines(box);
    const lines = [...box.children].filter((c) => !c.matches('.tb-ui'));
    return lines.map((c, j) => {
      const p = paragraphFrom(c, `b${j}`, { inBox: true });
      const tp = c.dataset.tp;
      p.source_index = tp != null && tp !== '' ? Number(tp) : null;
      p.source_unchanged = p.source_index != null && c.dataset.tsig === fingerprint(c);
      return p;
    });
  }

  function boxesFrom(host) {
    if (!host || !host.querySelectorAll) return [];
    const out = [];
    host.querySelectorAll(':scope > .doc-float-txbx').forEach((box) => {
      const isNew = box.dataset.new === '1';
      if (box.dataset.tb == null && !isNew) return; // shown only (inline text boxes)
      const changed = isNew || box.dataset.bsig !== fingerprint(box);
      if (!changed) return; // the file keeps it as it was
      const resized = isNew || box.dataset.resized === '1';
      out.push({
        offset_x_px: parseFloat(box.style.left) || 0,
        offset_y_px: parseFloat(box.style.top) || 0,
        width_px: resized ? parseFloat(box.style.width) || box.offsetWidth : Number(box.dataset.w),
        height_px: resized ? parseFloat(box.style.minHeight) || box.offsetHeight : Number(box.dataset.h),
        is_line: false,
        has_border: box.style.borderTopStyle === 'solid',
        behind_doc: box.style.zIndex === '0',
        paragraphs: boxParagraphs(box),
        source_box: isNew ? null : Number(box.dataset.tb),
        changed: true,
      });
    });
    return out;
  }

  function deletedBoxes(host) {
    if (!host?.dataset?.tbs) return [];
    const present = new Set([...host.querySelectorAll(':scope > .doc-float-txbx[data-tb]')].map((b) => Number(b.dataset.tb)));
    return host.dataset.tbs.split(',').filter((x) => x !== '').map(Number).filter((k) => !present.has(k));
  }

  // A run of loose inline nodes (text typed straight into the page) → one paragraph.
  function looseParagraph(nodes, host, idx) {
    const wrap = document.createElement('p');
    host.insertBefore(wrap, nodes[0]);
    nodes.forEach((n) => wrap.appendChild(n));
    return paragraphFrom(wrap, idx);
  }

  function tableFrom(tbl, idx) {
    const rich_rows = [];
    const rows = [];
    let pIdx = 0;
    for (const tr of tbl.rows) {
      const cells = [];
      const plain = [];
      for (const td of tr.cells) {
        const paras = [];
        const blocks = [...td.children].filter((c) => BLOCK_TAGS.has(c.tagName));
        if (blocks.length) blocks.forEach((b) => paras.push(paragraphFrom(b, ++pIdx)));
        else paras.push(paragraphFrom(td, ++pIdx));
        const cell = td.dataset.cell ? td.dataset.cell.split(',').map(Number) : null;
        cells.push({
          paragraphs: paras.map((p) => ({ ...p, source_index: null, source_unchanged: false })),
          colspan: td.colSpan || 1,
          rowspan: td.rowSpan || 1,
          vmerge_continue: false,
          bg: cssColorToHex(getComputedStyle(td).backgroundColor),
          border_all: false,
          border_top: cssBorder(td, 'Top'),
          border_right: cssBorder(td, 'Right'),
          border_bottom: cssBorder(td, 'Bottom'),
          border_left: cssBorder(td, 'Left'),
          width_pct: null,
          source_row: cell ? cell[0] : null,
          source_col: cell ? cell[1] : null,
          source_unchanged: !!cell && td.dataset.sig === fingerprint(td),
        });
        plain.push(paras.map((p) => p.text).join('\n'));
      }
      rich_rows.push(cells);
      rows.push(plain);
    }
    const cols = [...tbl.querySelectorAll(':scope > colgroup > col')].map((c) => parseFloat(c.style.width)).filter((w) => !isNaN(w));
    let col_widths_pct = cols;
    if (!cols.length && tbl.rows[0]) {
      const total = tbl.getBoundingClientRect().width || 1;
      col_widths_pct = [...tbl.rows[0].cells].flatMap((c) => {
        const w = (c.getBoundingClientRect().width / total) * 100;
        return Array(c.colSpan || 1).fill(w / (c.colSpan || 1));
      });
    }
    const src = tbl.dataset.src;
    return {
      id: `t${idx}`,
      rows,
      rich_rows,
      col_widths_pct,
      width_pt: round1(tbl.offsetWidth * PX_TO_PT) || null,
      indent_pt: round1((parseFloat(getComputedStyle(tbl).marginLeft) || 0) * PX_TO_PT),
      has_borders: !tbl.classList.contains('doc-table-noborder'),
      source_index: src != null && src !== '' ? Number(src) : null,
      source_unchanged: src != null && tbl.dataset.sig === fingerprint(tbl),
    };
  }

  // ---------------------------------------------------------------- public API
  const KeanDoc = {
    /** base64 of the .docx the document was opened from (kept to save without losing parts). */
    sourceB64: null,

    /** Remember the opened file and fingerprint every block that came from it. */
    markOpened(container, sourceB64) {
      KeanDoc.sourceB64 = sourceB64 || null;
      if (window.ThaiLayout) ThaiLayout.clear(container);
      container.querySelectorAll('.doc-float-txbx[data-tb]').forEach((box) => {
        box.querySelectorAll(':scope > [data-tp]').forEach((l) => { l.dataset.tsig = fingerprint(l); });
        box.dataset.bsig = fingerprint(box);
        const host = box.parentElement;
        if (host) host.dataset.tbs = [...host.querySelectorAll(':scope > .doc-float-txbx[data-tb]')].map((b) => b.dataset.tb).join(',');
      });
      container.querySelectorAll('[data-src]').forEach((el) => { el.dataset.sig = fingerprint(el); });
      container.querySelectorAll('td[data-cell]').forEach((el) => { el.dataset.sig = fingerprint(el); });
    },

    /** Forget the original file (new document, plain text, recent file without it). */
    forgetSource() {
      KeanDoc.sourceB64 = null;
    },

    /** Removes the original-file markers from pasted markup, so a pasted copy is new text. */
    cleanPastedHtml(html) {
      const div = document.createElement('div');
      div.innerHTML = html;
      div.querySelectorAll('[data-src],[data-sig],[data-cell]').forEach((el) => {
        el.removeAttribute('data-src');
        el.removeAttribute('data-sig');
        el.removeAttribute('data-cell');
      });
      div.querySelectorAll('span.tdj').forEach((s) => s.replaceWith(...s.childNodes));
      const tw = document.createTreeWalker(div, NodeFilter.SHOW_TEXT);
      for (let n = tw.nextNode(); n; n = tw.nextNode()) if (n.data.includes('\u200B')) n.data = n.data.replace(/\u200B/g, '');
      div.querySelectorAll('script, style, meta, link').forEach((x) => x.remove());
      div.querySelectorAll('*').forEach((el) => {
        [...el.attributes].forEach((a) => { if (/^on/i.test(a.name)) el.removeAttribute(a.name); });
      });
      return div.innerHTML;
    },

    /** Reads the editor into the Word model the Rust writer expects. */
    collect({ title, author, margins, sarabunType }) {
      if (window.ThaiLayout) ThaiLayout.clear();
      const blocks = [];
      let pIdx = 0;
      let tIdx = 0;
      const seenSrc = new Set();
      const pages = [...document.querySelectorAll('#pagesContainer .doc-page')];
      pages.forEach((page, pi) => {
        const inner = page.querySelector('.doc-page-inner');
        if (!inner) return;
        if (pi > 0 && page.dataset.userBreak === '1') blocks.push({ type: 'page_break' });
        const visit = (host, extraIndentPt = 0) => {
          let loose = [];
          const flushLoose = () => {
            const meaningful = loose.some((n) => n.nodeType === Node.ELEMENT_NODE || n.data.trim());
            if (meaningful) blocks.push({ type: 'paragraph', ...looseParagraph(loose, host, ++pIdx) });
            loose = [];
          };
          for (const n of [...host.childNodes]) {
            if (n.nodeType === Node.ELEMENT_NODE && n.matches(DISPLAY_ONLY)) continue;
            if (n.nodeType === Node.TEXT_NODE || (n.nodeType === Node.ELEMENT_NODE && !BLOCK_TAGS.has(n.tagName) && !['TABLE', 'UL', 'OL', 'HR'].includes(n.tagName))) {
              if (n.nodeType === Node.ELEMENT_NODE && n.tagName === 'BR' && !loose.length) {
                blocks.push({ type: 'paragraph', ...paragraphFrom(document.createElement('p'), ++pIdx) });
                continue;
              }
              loose.push(n);
              continue;
            }
            flushLoose();
            const el = n;
            if (el.tagName === 'TABLE') {
              const t = tableFrom(el, ++tIdx);
              if (t.source_index != null) {
                if (seenSrc.has(`t${t.source_index}`)) { t.source_index = null; t.source_unchanged = false; }
                seenSrc.add(`t${t.source_index}`);
              }
              blocks.push({ type: 'table', ...t });
            } else if (el.tagName === 'UL' || el.tagName === 'OL') {
              [...el.children].filter((li) => li.tagName === 'LI').forEach((li, i) => {
                const prefix = el.tagName === 'OL' ? `${i + 1}. ` : '• ';
                blocks.push({ type: 'paragraph', ...paragraphFrom(li, ++pIdx, { prefix, extraIndentPt: extraIndentPt + 18 }) });
              });
            } else if (el.tagName === 'HR') {
              blocks.push({ type: 'paragraph', ...paragraphFrom(document.createElement('p'), ++pIdx) });
            } else if (el.tagName === 'DIV' && [...el.children].some((c) => BLOCK_TAGS.has(c.tagName) || c.tagName === 'TABLE')) {
              visit(el, extraIndentPt);
            } else {
              blocks.push({ type: 'paragraph', ...paragraphFrom(el, ++pIdx, { extraIndentPt }) });
            }
          }
          flushLoose();
        };
        visit(inner);
      });
      if (!blocks.length) blocks.push({ type: 'paragraph', ...paragraphFrom(document.createElement('p'), 1) });

      const paragraphs = blocks.filter((b) => b.type === 'paragraph').map(({ type, ...p }) => p);
      const tables = blocks.filter((b) => b.type === 'table').map(({ type, ...t }) => t);
      const images = document.querySelectorAll('#pagesContainer .doc-page-inner img').length;
      if (window.ThaiLayout) ThaiLayout.schedule(50);
      return {
        title,
        author,
        page_size: 'A4',
        margins,
        sarabun_type: sarabunType || null,
        paragraphs,
        tables,
        blocks,
        rendered_html: null,
        page_count_estimate: pages.length,
        image_count: images,
        garuda_detected: images > 0,
        source_format: 'docx',
        source_docx_b64: KeanDoc.sourceB64,
      };
    },

    fingerprint,
  };

  window.KeanEngine = KeanEngine;
  window.KeanDoc = KeanDoc;
})();
