// ================================================================
// IngUn Kean — Word tools: fonts you bring, character spacing, Tab, and the
// paragraph layout of Thai official letters.
// ================================================================
//  * Fonts: a .ttf / .otf / .woff / .woff2 file picked by the user is read on the
//    device (its real family name comes from the font's own `name` table), kept in
//    this device's IndexedDB and registered with the CSS Font Loading API. Nothing
//    is downloaded or sent anywhere. The font manager lists every font the open
//    document uses and whether this device really has it, because a missing font
//    is shown with another font of other widths, and lines then break elsewhere.
//  * Character spacing works like Word's Font ▸ Advanced ▸ Spacing (Expanded /
//    Condensed by n pt) on the selection, or on the whole paragraph when nothing is
//    selected. It is saved to the .docx as w:spacing on the runs.
//  * Tab: at the start of a paragraph it sets the first-line indent to 2.5 cm (the
//    usual indent of Thai official letters); elsewhere it moves to the next default
//    tab stop (1.27 cm, Word's default). Shift+Tab at the start removes the indent.
(function () {
  const $ = (s) => document.querySelector(s);
  const $$ = (s) => [...document.querySelectorAll(s)];
  const PX_PER_PT = 96 / 72;
  const GOV_INDENT_CM = 2.5;
  const DEFAULT_TAB_PT = 36; // 1.27 cm
  const toast = (m) => (typeof showToast === 'function' ? showToast(m) : console.log(m));
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const relayout = (ms = 60) => { if (window.ThaiLayout) ThaiLayout.schedule(ms); };

  // ---------------------------------------------------------------- fonts
  const DB_NAME = 'ingun-kean-fonts';
  const STORE = 'fonts';

  function openDb() {
    return new Promise((resolve, reject) => {
      if (!window.indexedDB) return reject(new Error('no IndexedDB'));
      const req = indexedDB.open(DB_NAME, 1);
      req.onupgradeneeded = () => req.result.createObjectStore(STORE, { keyPath: 'id' });
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
  }
  async function dbAll() {
    const db = await openDb();
    return new Promise((resolve, reject) => {
      const req = db.transaction(STORE).objectStore(STORE).getAll();
      req.onsuccess = () => resolve(req.result || []);
      req.onerror = () => reject(req.error);
    });
  }
  async function dbPut(rec) {
    const db = await openDb();
    return new Promise((resolve, reject) => {
      const tx = db.transaction(STORE, 'readwrite');
      tx.objectStore(STORE).put(rec);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  }
  async function dbDelete(id) {
    const db = await openDb();
    return new Promise((resolve, reject) => {
      const tx = db.transaction(STORE, 'readwrite');
      tx.objectStore(STORE).delete(id);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  }

  /**
   * Reads family, weight and italic from an OpenType/TrueType file (sfnt).
   * WOFF/WOFF2 files are compressed; for those the family comes from the file name
   * and the browser still reads the font itself.
   */
  function readFontInfo(buf, fileName) {
    const fallbackFamily = fileName.replace(/\.(ttf|otf|woff2?)$/i, '').replace(/[-_ ]?(bold|italic|bolditalic|regular)$/i, '').trim();
    const info = { family: fallbackFamily, weight: /bold/i.test(fileName) ? '700' : '400', style: /italic/i.test(fileName) ? 'italic' : 'normal' };
    try {
      const v = new DataView(buf);
      const tag = v.getUint32(0);
      if (tag !== 0x00010000 && tag !== 0x4f54544f && tag !== 0x74727565) return info; // not plain sfnt
      const numTables = v.getUint16(4);
      const tables = {};
      for (let i = 0; i < numTables; i++) {
        const o = 12 + i * 16;
        const t = String.fromCharCode(v.getUint8(o), v.getUint8(o + 1), v.getUint8(o + 2), v.getUint8(o + 3));
        tables[t] = { offset: v.getUint32(o + 8), length: v.getUint32(o + 12) };
      }
      if (tables.name) {
        const base = tables.name.offset;
        const count = v.getUint16(base + 2);
        const strBase = base + v.getUint16(base + 4);
        const names = {};
        for (let i = 0; i < count; i++) {
          const r = base + 6 + i * 12;
          const platform = v.getUint16(r);
          const encoding = v.getUint16(r + 2);
          const nameId = v.getUint16(r + 6);
          const len = v.getUint16(r + 8);
          const off = strBase + v.getUint16(r + 10);
          if (![1, 2, 16].includes(nameId)) continue;
          let s = '';
          if (platform === 3 || platform === 0) {
            for (let k = 0; k + 1 < len; k += 2) s += String.fromCharCode(v.getUint16(off + k));
          } else if (platform === 1 && encoding === 0) {
            for (let k = 0; k < len; k++) s += String.fromCharCode(v.getUint8(off + k));
          } else continue;
          // Prefer Windows (3) names, which carry the full Unicode family such as "TH SarabunIT๙".
          if (!names[nameId] || platform === 3) names[nameId] = s;
        }
        const fam = (names[16] || names[1] || '').trim();
        if (fam) info.family = fam;
      }
      if (tables['OS/2']) {
        const o = tables['OS/2'].offset;
        const weight = v.getUint16(o + 4);
        const fsSelection = v.getUint16(o + 62);
        info.weight = String(weight >= 600 ? 700 : weight <= 0 ? 400 : Math.round(weight / 100) * 100);
        info.style = fsSelection & 1 ? 'italic' : 'normal';
      }
    } catch { /* keep the file-name guess */ }
    return info;
  }

  const loaded = new Map(); // id -> FontFace

  async function registerFont(rec) {
    if (loaded.has(rec.id)) return loaded.get(rec.id);
    const face = new FontFace(rec.family, rec.data, { weight: rec.weight, style: rec.style });
    await face.load();
    document.fonts.add(face);
    loaded.set(rec.id, face);
    addFamilyOption(rec.family);
    return face;
  }

  function addFamilyOption(family) {
    const sel = $('#fontFamily');
    if (!sel || [...sel.options].some((o) => o.value === family)) return;
    const o = document.createElement('option');
    o.value = family;
    o.textContent = `${family} (นำเข้า)`;
    sel.appendChild(o);
  }

  async function importFontFiles(files) {
    let ok = 0;
    for (const file of files) {
      if (file.size > 30 * 1024 * 1024) { toast(`${file.name} ใหญ่เกิน 30 MB`); continue; }
      try {
        const data = await file.arrayBuffer();
        // Some phone file apps hand over files without their extension, so the
        // first four bytes decide: TrueType, OpenType (OTTO), Apple 'true', WOFF, WOFF2.
        const magic = data.byteLength >= 4 ? new DataView(data).getUint32(0) : 0;
        const isFont = [0x00010000, 0x4f54544f, 0x74727565, 0x774f4646, 0x774f4632].includes(magic);
        if (!isFont) { toast(`${file.name} ไม่ใช่ไฟล์แบบอักษร (.ttf .otf .woff .woff2)`); continue; }
        const info = readFontInfo(data, file.name);
        const rec = { id: `${info.family}|${info.weight}|${info.style}`, ...info, fileName: file.name, size: file.size, data, added: Date.now() };
        const old = loaded.get(rec.id);
        if (old) { document.fonts.delete(old); loaded.delete(rec.id); }
        await registerFont(rec);
        await dbPut(rec).catch(() => toast('ใช้แบบอักษรได้ในรอบนี้ แต่เครื่องนี้ไม่ให้เก็บไว้ใช้ครั้งหน้า'));
        ok++;
        toast(`นำเข้าแบบอักษร ${info.family}${info.weight === '700' ? ' ตัวหนา' : ''}${info.style === 'italic' ? ' ตัวเอียง' : ''} แล้ว`);
      } catch (e) {
        toast(`อ่านไฟล์ ${file.name} ไม่ได้: ${e.message || e}`);
      }
    }
    if (ok) { relayout(50); renderFontManager(); }
  }

  async function loadSavedFonts() {
    if (!window.FontFace || !document.fonts) return;
    try {
      const recs = await dbAll();
      await Promise.all(recs.map((r) => registerFont(r).catch(() => null)));
      if (recs.length) relayout(50);
    } catch { /* IndexedDB blocked: nothing saved */ }
  }

  /** Fonts the open document asks for (first family of every styled element). */
  function documentFonts() {
    const set = new Map();
    $$('.doc-page-inner, .doc-page-inner *').forEach((el) => {
      if (el.closest('.doc-float-img')) return;
      const fam = (el.style && el.style.fontFamily) || (el.classList.contains('doc-page-inner') ? getComputedStyle(el).fontFamily : '');
      if (!fam) return;
      const first = fam.split(',')[0].replace(/["']/g, '').trim();
      if (first && !/^(serif|sans-serif|monospace|system-ui|inherit)$/i.test(first)) set.set(first, (set.get(first) || 0) + 1);
    });
    return [...set.keys()];
  }

  function fontStatus(family) {
    const imported = [...loaded.values()].some((f) => f.family.replace(/["']/g, '') === family) || !!window.IngUnSharedFonts?.families.has(family);
    if (imported) return { ok: true, text: 'นำเข้าแล้ว' };
    const has = window.ThaiLayout ? ThaiLayout.fontAvailable(family) : true;
    return has ? { ok: true, text: 'มีในเครื่อง' } : { ok: false, text: 'ไม่มีในเครื่อง ใช้แบบอักษรอื่นแทน บรรทัดอาจตัดไม่ตรงกับ Word' };
  }

  async function renderFontManager() {
    const box = $('#fontManagerBody');
    if (!box) return;
    const docFonts = documentFonts();
    let recs = [];
    try { recs = await dbAll(); } catch { /* none */ }
    const docRows = docFonts.length
      ? docFonts.map((f) => {
        const s = fontStatus(f);
        return `<li class="${s.ok ? 'ok' : 'bad'}"><span class="fm-name" style="font-family:'${esc(f)}',sans-serif">${esc(f)}</span><span class="fm-state">${s.ok ? '✅' : '⚠️'} ${esc(s.text)}</span></li>`;
      }).join('')
      : '<li>ยังไม่ได้เปิดเอกสาร</li>';
    const impRows = recs.length
      ? recs.map((r) => `<li><span class="fm-name" style="font-family:'${esc(r.family)}',sans-serif;font-weight:${r.weight};font-style:${r.style}">${esc(r.family)}</span><span class="fm-state">${r.weight === '700' ? 'หนา' : 'ปกติ'}${r.style === 'italic' ? ' เอียง' : ''} • ${esc(r.fileName)}</span><button class="rbtn-sm" data-font-del="${esc(r.id)}">ลบ</button></li>`).join('')
      : '<li>ยังไม่มี</li>';
    const shared = window.IngUnSharedFonts ? await window.IngUnSharedFonts.ready : [];
    const sharedRows = shared.length
      ? `<h4>จาก IngUn Office</h4><ul class="fm-list">${shared.map((r) => `<li><span class="fm-name" style="font-family:'${esc(r.family)}',sans-serif;font-weight:${r.weight};font-style:${r.style}">${esc(r.family)}</span><span class="fm-state">${r.weight === '700' ? 'หนา' : 'ปกติ'}${r.style === 'italic' ? ' เอียง' : ''} • จัดการได้ในแอป IngUn Office</span></li>`).join('')}</ul>`
      : '';
    box.innerHTML = `
      <p class="fm-hint">แบบอักษรที่ไม่มีในเครื่องจะแสดงด้วยแบบอักษรอื่นที่กว้างไม่เท่ากัน จุดตัดบรรทัดจึงต่างจาก Word นำเข้าไฟล์แบบอักษรตัวเดียวกับที่ใช้ใน Word (ปกติ หนา เอียง หนาเอียง) เพื่อให้ตรงกัน ไฟล์เก็บไว้ในเครื่องนี้เท่านั้น</p>
      <h4>แบบอักษรในเอกสารนี้</h4><ul class="fm-list">${docRows}</ul>
      <h4>แบบอักษรที่นำเข้าไว้</h4><ul class="fm-list">${impRows}</ul>${sharedRows}`;
    box.querySelectorAll('[data-font-del]').forEach((b) => b.addEventListener('click', async () => {
      const id = b.dataset.fontDel;
      const face = loaded.get(id);
      if (face) { document.fonts.delete(face); loaded.delete(id); }
      await dbDelete(id).catch(() => null);
      relayout(50);
      renderFontManager();
    }));
  }

  function openFontManager() {
    $('#fontModal').hidden = false;
    renderFontManager();
  }

  /** After a file opens: say which of its fonts this device lacks. */
  function checkDocumentFonts() {
    const missing = documentFonts().filter((f) => !fontStatus(f).ok);
    const bar = $('#fontWarnBar');
    if (!bar) return;
    if (!missing.length) { bar.hidden = true; return; }
    bar.innerHTML = `<span>⚠️ เครื่องนี้ไม่มีแบบอักษร <b>${missing.map(esc).join(', ')}</b> จึงแสดงด้วยแบบอักษรอื่น บรรทัดอาจตัดไม่ตรงกับ Word (ไฟล์ที่บันทึกยังใช้แบบอักษรเดิม)</span><button class="rbtn-sm" id="fontWarnImport">นำเข้าแบบอักษร</button><button class="rbtn-sm" onclick="this.parentElement.hidden=true">✕</button>`;
    bar.hidden = false;
    $('#fontWarnImport').addEventListener('click', () => $('#fontImportInput').click());
  }

  // ---------------------------------------------------------------- character spacing
  let savedRange = null;
  document.addEventListener('selectionchange', () => {
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount) return;
    const r = sel.getRangeAt(0);
    const n = r.commonAncestorContainer;
    const el = n.nodeType === 1 ? n : n.parentElement;
    if (el && el.closest && el.closest('.doc-page-inner')) savedRange = r.cloneRange();
  });

  const BLOCK = 'p, h1, h2, h3, li, td, th';

  function targetRange() {
    if (!savedRange) return null;
    const r = savedRange.cloneRange();
    if (r.collapsed) {
      const n = r.startContainer;
      const el = n.nodeType === 1 ? n : n.parentElement;
      const block = el && el.closest(BLOCK);
      if (!block) return null;
      r.selectNodeContents(block);
    }
    return r;
  }

  function textNodesIn(range) {
    const root = range.commonAncestorContainer.nodeType === 1 ? range.commonAncestorContainer : range.commonAncestorContainer.parentNode;
    const out = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode: (t) => {
        if (!t.nodeValue || !t.nodeValue.replace(/\u200B/g, '').length) return NodeFilter.FILTER_REJECT;
        if (t.parentElement && t.parentElement.closest('.doc-tab, .doc-float-line, .doc-page-num')) return NodeFilter.FILTER_REJECT;
        try { return range.intersectsNode(t) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT; } catch { return NodeFilter.FILTER_REJECT; }
      },
    });
    while (walker.nextNode()) out.push(walker.currentNode);
    return out;
  }

  /** Letter spacing of a node in pt, not counting Thai distribution display spans. */
  function ownSpacingPt(el) {
    for (let n = el; n && !n.matches?.(BLOCK) && !n.classList?.contains('doc-page-inner'); n = n.parentElement) {
      if (n.classList?.contains('tdj')) continue;
      if (n.style?.letterSpacing) {
        const v = n.style.letterSpacing;
        if (v.endsWith('pt')) return parseFloat(v) || 0;
        return (parseFloat(getComputedStyle(n).letterSpacing) || 0) / PX_PER_PT;
      }
    }
    return 0;
  }

  /** Sets (mode 'set') or adds (mode 'add') character spacing in pt on the target text. */
  function applySpacing(valuePt, mode) {
    const range = targetRange();
    if (!range) { toast('วางเคอร์เซอร์หรือเลือกข้อความในเอกสารก่อน'); return; }
    const nodes = textNodesIn(range);
    if (!nodes.length) return;
    const blocks = new Set();
    let shown = null;
    nodes.forEach((t) => {
      let node = t;
      if (node === range.endContainer && range.endOffset < node.length) node.splitText(range.endOffset);
      if (node === range.startContainer && range.startOffset > 0) node = node.splitText(range.startOffset);
      const cur = ownSpacingPt(node.parentElement);
      const next = Math.round((mode === 'add' ? cur + valuePt : valuePt) * 20) / 20; // Word's 1/20 pt
      const clamped = Math.max(-2, Math.min(4, next));
      shown = clamped;
      let span = node.parentElement;
      const solo = span && span.tagName === 'SPAN' && span.childNodes.length === 1
        && !span.classList.contains('tdj') && !span.classList.contains('doc-tab') && !span.classList.contains('doc-float-txbx');
      if (!solo) {
        span = document.createElement('span');
        node.parentNode.insertBefore(span, node);
        span.appendChild(node);
      }
      span.style.letterSpacing = Math.abs(clamped) < 0.001 ? '' : `${clamped}pt`;
      if (!span.getAttribute('style')) span.removeAttribute('style');
      const b = span.closest(BLOCK);
      if (b) blocks.add(b);
    });
    blocks.forEach((b) => window.ThaiLayout && ThaiLayout.release(b));
    const sel = window.getSelection();
    sel.removeAllRanges();
    const keep = document.createRange();
    keep.setStartBefore(nodes[0]);
    keep.setEndAfter(nodes[nodes.length - 1]);
    sel.addRange(keep);
    relayout(80);
    document.dispatchEvent(new Event('input'));
    if (shown !== null) {
      const word = shown > 0 ? `ขยาย ${shown} pt` : shown < 0 ? `บีบ ${Math.abs(shown)} pt` : 'ปกติ';
      toast(`ระยะห่างตัวอักษร: ${word}`);
      const sb = $('#sbSpacing');
      if (sb) sb.textContent = word;
    }
  }

  function openSpacingDialog() {
    const range = targetRange();
    const first = range && textNodesIn(range)[0];
    const cur = first ? ownSpacingPt(first.parentElement) : 0;
    $('#spMode').value = cur > 0 ? 'expand' : cur < 0 ? 'condense' : 'normal';
    $('#spBy').value = Math.abs(cur).toFixed(2).replace(/\.?0+$/, '') || '0';
    updatePreview();
    $('#spacingModal').hidden = false;
  }
  function dialogValue() {
    const mode = $('#spMode').value;
    const by = Math.abs(parseFloat($('#spBy').value) || 0);
    return mode === 'expand' ? by : mode === 'condense' ? -by : 0;
  }
  function updatePreview() {
    const pv = $('#spPreview');
    if (pv) pv.style.letterSpacing = `${dialogValue()}pt`;
    $('#spBy').disabled = $('#spMode').value === 'normal';
  }

  // ---------------------------------------------------------------- Tab and official paragraph
  function caretInfo() {
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount) return null;
    const r = sel.getRangeAt(0);
    const el = r.startContainer.nodeType === 1 ? r.startContainer : r.startContainer.parentElement;
    const block = el && el.closest('.doc-page-inner p, .doc-page-inner h1, .doc-page-inner h2, .doc-page-inner h3, .doc-page-inner li');
    if (!block) return null;
    const before = document.createRange();
    before.selectNodeContents(block);
    before.setEnd(r.startContainer, r.startOffset);
    const atStart = !before.toString().replace(/[\u200B\s]/g, '').length && !before.cloneContents().querySelector?.('.doc-tab, img');
    return { sel, range: r, block, atStart };
  }

  function insertTab() {
    const c = caretInfo();
    if (!c) return false;
    const { range, block } = c;
    if (!range.collapsed) range.deleteContents();
    // Distance from the paragraph's left edge to the caret, in pt (unscaled).
    const zoom = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--zoom')) || 1;
    const rects = range.getClientRects();
    const caretX = rects.length ? rects[0].left : block.getBoundingClientRect().left;
    const xPt = (caretX - block.getBoundingClientRect().left) / zoom / PX_PER_PT - (parseFloat(getComputedStyle(block).paddingLeft) || 0) / PX_PER_PT;
    const nextStop = (Math.floor(xPt / DEFAULT_TAB_PT + 0.001) + 1) * DEFAULT_TAB_PT;
    const w = Math.max(3, nextStop - xPt);
    const tab = document.createElement('span');
    tab.className = 'doc-tab';
    tab.contentEditable = 'false';
    tab.style.display = 'inline-block';
    tab.style.width = `${w.toFixed(1)}pt`;
    tab.textContent = '\u00A0';
    range.insertNode(tab);
    const after = document.createRange();
    after.setStartAfter(tab);
    after.collapse(true);
    c.sel.removeAllRanges();
    c.sel.addRange(after);
    return true;
  }

  function onTab(e) {
    if (e.key !== 'Tab' || e.ctrlKey || e.metaKey || e.altKey) return;
    const c = caretInfo();
    if (!c) return;
    if (c.block.closest('td, th')) return; // let tables keep their own Tab
    e.preventDefault();
    const indent = parseFloat(c.block.style.textIndent) || 0;
    if (c.atStart && c.range.collapsed) {
      if (e.shiftKey) { c.block.style.textIndent = ''; toast('ยกเลิกย่อหน้าบรรทัดแรก'); }
      else if (!indent) { c.block.style.textIndent = `${GOV_INDENT_CM}cm`; toast(`ย่อหน้าบรรทัดแรก ${GOV_INDENT_CM} ซม.`); }
      else insertTab();
    } else if (!e.shiftKey) {
      insertTab();
    }
    window.ThaiLayout && ThaiLayout.release(c.block);
    relayout(300);
    document.dispatchEvent(new Event('input'));
  }

  function applyGovParagraph() {
    const blocks = typeof getTargetBlocks === 'function' ? getTargetBlocks() : [];
    if (typeof restoreEditorSelection === 'function') restoreEditorSelection();
    blocks.forEach((b) => {
      b.style.textIndent = `${GOV_INDENT_CM}cm`;
      b.style.lineHeight = '1.08'; // Word "single" (see HTML_LINE_FACTOR in docx_write.rs)
      b.style.marginTop = '6pt';
      b.style.marginBottom = '0pt';
    });
    if (typeof applyAlignment === 'function') applyAlignment('thai');
    toast(`ย่อหน้าราชการ: ย่อหน้า ${GOV_INDENT_CM} ซม. • บรรทัดเดียว • ก่อนย่อหน้า 6 pt • กระจายแบบไทย (${blocks.length} ย่อหน้า)`);
  }

  // ---------------------------------------------------------------- wiring
  function wire() {
    const on = (id, ev, fn) => { const el = document.getElementById(id); if (el) el.addEventListener(ev, fn); };
    on('btnImportFont', 'click', () => $('#fontImportInput').click());
    on('fontImportInput', 'change', (e) => { importFontFiles([...(e.target.files || [])]); e.target.value = ''; });
    on('btnFontManager', 'click', openFontManager);
    on('btnFontGuide', 'click', openFontManager);
    on('btnHelpFonts', 'click', openFontManager);
    on('fmImport', 'click', () => $('#fontImportInput').click());
    on('btnCondense', 'click', () => applySpacing(-0.1, 'add'));
    on('btnExpand', 'click', () => applySpacing(0.1, 'add'));
    on('btnCharSpacing', 'click', openSpacingDialog);
    on('spMode', 'change', updatePreview);
    on('spBy', 'input', updatePreview);
    on('spApply', 'click', () => { applySpacing(dialogValue(), 'set'); $('#spacingModal').hidden = true; });
    on('spReset', 'click', () => { applySpacing(0, 'set'); $('#spacingModal').hidden = true; });
    on('btnGovPara', 'click', applyGovParagraph);
    document.addEventListener('keydown', (e) => {
      if (!e.target.closest || !e.target.closest('.doc-page-inner')) return;
      onTab(e);
      // Ctrl+Shift+[ / ] : condense / expand by 0.1 pt
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && (e.code === 'BracketLeft' || e.code === 'BracketRight')) {
        e.preventDefault();
        applySpacing(e.code === 'BracketLeft' ? -0.1 : 0.1, 'add');
      }
    });
    loadSavedFonts();
  }

  window.KeanOfficeTools = { importFontFiles, checkDocumentFonts, openFontManager, applySpacing, applyGovParagraph, readFontInfo };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', wire);
  else wire();
})();
