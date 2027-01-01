// Desktop/Android app only (native save dialog, print). Document work goes through
// KeanEngine (kean-doc.js), which also works in the browser through the IngUn server.
const invoke = window.__TAURI__?.core?.invoke;
const engine = (cmd, args) => KeanEngine.call(cmd, args);
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

let toastTimer;
function showToast(msg) {
  const el = $('#toast');
  el.textContent = msg;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.hidden = true), 3000);
}

function escapeHtml(s) {
  return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function b64FromBytes(bytes) {
  let bin = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) bin += String.fromCharCode(...bytes.subarray(i, i + chunk));
  return btoa(bin);
}

function downloadBase64(b64, filename, mime) {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  const blob = new Blob([bytes], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

// ================================================================
// State & Recent Files (persisted in localStorage)
// ================================================================
let margins = { top_cm: 2.5, right_cm: 2.0, bottom_cm: 2.0, left_cm: 3.0 };
let pageW = 21.0;
let pageH = 29.7;
let zoomPct = 100;
let watermarkText = '';
let recentDocs = JSON.parse(localStorage.getItem('ingun_kean_recents') || '[]');
let comments = JSON.parse(localStorage.getItem('ingun_kean_comments') || '[]');
let activeRecTab = 'recent';
let formatPainterStyle = null;
let autoSaveTimer = null;

function saveRecent(title, html, sourceLabel = 'IngUn Kean') {
  const existing = recentDocs.find((r) => r.title === title);
  const entry = {
    id: existing?.id || 'doc_' + Date.now(),
    title,
    source: sourceLabel,
    updatedAt: new Date().toISOString(),
    pinned: existing?.pinned || false,
    html: html.length <= 2_500_000 ? html : null,
  };
  recentDocs = [entry, ...recentDocs.filter((r) => r.title !== title)].slice(0, 20);
  try {
    localStorage.setItem('ingun_kean_recents', JSON.stringify(recentDocs));
  } catch {
    // quota fallback: keep metadata only
    recentDocs = recentDocs.map((r, i) => (i > 4 ? { ...r, html: null } : r));
    try { localStorage.setItem('ingun_kean_recents', JSON.stringify(recentDocs)); } catch {}
  }
  renderRecents();
}

function renderRecents() {
  const list = activeRecTab === 'pinned' ? recentDocs.filter((r) => r.pinned) : recentDocs;
  if (!list.length) {
    $('#recentList').innerHTML = `<div class="empty-rec">${activeRecTab === 'pinned' ? 'ยังไม่มีเอกสารที่ปักหมุด กดไอคอน 📌 เพื่อปักหมุดเอกสารที่ใช้บ่อย' : 'ยังไม่มีเอกสารล่าสุด — กด “เอกสารเปล่า” หรือ “เปิดจากเครื่อง” เพื่อเริ่มต้น'}</div>`;
    return;
  }
  $('#recentList').innerHTML = list.map((r) => {
    const dt = new Date(r.updatedAt).toLocaleString('th-TH', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
    return `<div class="rec-row" data-rid="${r.id}">
      <div class="rec-left">
        <div class="rec-ico">W</div>
        <div class="rec-info"><b>${escapeHtml(r.title)}</b><small>${escapeHtml(r.source)}</small></div>
      </div>
      <div class="rec-right">
        <span>${dt}</span>
        <button class="pin-btn ${r.pinned ? 'pinned' : ''}" data-pin="${r.id}" title="ปักหมุด">📌</button>
      </div>
    </div>`;
  }).join('');
  $$('[data-pin]').forEach((b) =>
    b.addEventListener('click', (e) => {
      e.stopPropagation();
      const doc = recentDocs.find((r) => r.id === b.dataset.pin);
      if (doc) { doc.pinned = !doc.pinned; localStorage.setItem('ingun_kean_recents', JSON.stringify(recentDocs)); renderRecents(); }
    })
  );
  $$('.rec-row').forEach((row) =>
    row.addEventListener('click', () => {
      const doc = recentDocs.find((r) => r.id === row.dataset.rid);
      if (!doc) return;
      if (doc.html) openEditor(doc.title, doc.html);
      else showToast('กรุณากด “เปิดจากเครื่อง” เพื่อเปิดไฟล์ขนาดใหญ่นี้');
    })
  );
}

// ================================================================
// Start / Home Screen (Image 3)
// ================================================================
function setGreeting() {
  const h = new Date().getHours();
  $('#startGreeting').textContent = h < 12 ? 'สวัสดีตอนเช้า' : h < 18 ? 'สวัสดีตอนบ่าย' : 'สวัสดีตอนเย็น';
}

const TEMPLATES = {
  blank: {
    title: 'Document1',
    margins: { top_cm: 2.5, right_cm: 2.0, bottom_cm: 2.0, left_cm: 3.0 },
    html: `<div class="doc-page" data-page="1"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true" spellcheck="false"><p><br/></p></div><div class="doc-page-num">หน้า 1 / 1</div></div>`,
  },
  memo: {
    title: 'บันทึกข้อความ',
    margins: { top_cm: 2.5, right_cm: 2.0, bottom_cm: 2.0, left_cm: 3.0 },
    html: `<div class="doc-page" data-page="1"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true" spellcheck="false" style="font-family:'TH SarabunPSK','TH SarabunIT๙',sans-serif;font-size:16pt;line-height:1.08;">
      <p style="text-align:center;color:#605e5c;font-size:10pt;border:1px dashed #a19f9d;width:62px;padding:6px 0;margin-bottom:4pt;">ครุฑ 1.5 ซม.</p>
      <p style="text-align:center;font-size:29pt;font-weight:700;margin-top:-26pt;margin-bottom:8pt;">บันทึกข้อความ</p>
      <p><b>ส่วนราชการ</b>&nbsp;&nbsp;...........................................................................................</p>
      <p><b>ที่</b>&nbsp;&nbsp;...........................................&emsp;&emsp;&emsp;<b>วันที่</b>&nbsp;&nbsp;${new Date().toLocaleDateString('th-TH', { day: 'numeric', month: 'long', year: 'numeric' })}</p>
      <p style="border-bottom:1px solid #323130;padding-bottom:4pt;margin-bottom:10pt;"><b>เรื่อง</b>&nbsp;&nbsp;...........................................................................................................</p>
      <p>เรียน&nbsp;&nbsp;...................................................</p>
      <p class="thai-dist" style="text-indent:2.5cm;margin-top:6pt;">ด้วย...</p>
    </div><div class="doc-page-num">หน้า 1 / 1</div></div>`,
  },
  external: {
    title: 'หนังสือภายนอก',
    margins: { top_cm: 2.5, right_cm: 2.0, bottom_cm: 2.0, left_cm: 3.0 },
    html: `<div class="doc-page" data-page="1"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true" spellcheck="false" style="font-family:'TH SarabunPSK','TH SarabunIT๙',sans-serif;font-size:16pt;line-height:1.08;">
      <p style="text-align:center;color:#605e5c;font-size:10pt;border:1px dashed #a19f9d;width:96px;margin:0 auto 10pt auto;padding:18px 0;">ครุฑ 3.0 ซม.</p>
      <p>ที่&nbsp;&nbsp;.................................&emsp;&emsp;&emsp;&emsp;&emsp;ส่วนราชการเจ้าของหนังสือ</p>
      <p style="text-align:center;margin-top:8pt;">วันที่&nbsp;&nbsp;${new Date().toLocaleDateString('th-TH', { day: 'numeric', month: 'long', year: 'numeric' })}</p>
      <p style="margin-top:8pt;">เรื่อง&nbsp;&nbsp;..................................................................</p>
      <p>เรียน&nbsp;&nbsp;..................................................................</p>
      <p class="thai-dist" style="text-indent:2.5cm;margin-top:8pt;">ด้วย...</p>
    </div><div class="doc-page-num">หน้า 1 / 1</div></div>`,
  },
  court17: {
    title: 'แบบฟอร์มศาล (17pt)',
    margins: { top_cm: 1.5, right_cm: 1.5, bottom_cm: 1.5, left_cm: 2.5 },
    html: `<div class="doc-page" data-page="1"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true" spellcheck="false" style="font-family:'TH SarabunIT๙','TH SarabunPSK',sans-serif;font-size:17pt;line-height:1.05;">
      <p style="text-align:center;font-weight:700;">รายงานเจ้าหน้าที่</p>
      <p style="text-align:center;">ศาลจังหวัด..................................</p>
      <p style="text-align:center;">คดีหมายเลขดำที่ ................../๒๕๖๙</p>
      <p style="text-indent:2.5cm;margin-top:10pt;">ข้าพเจ้า .......................................... ตำแหน่ง ..........................................</p>
    </div><div class="doc-page-num">หน้า 1 / 1</div></div>`,
  },
  report: {
    title: 'รายงานสรุป',
    margins: { top_cm: 2.5, right_cm: 2.0, bottom_cm: 2.0, left_cm: 3.0 },
    html: `<div class="doc-page" data-page="1"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true" spellcheck="false" style="font-family:'TH SarabunPSK','TH SarabunIT๙',sans-serif;font-size:16pt;line-height:1.15;">
      <h1 style="color:#2b579a;margin:0 0 6pt 0;font-size:24pt;">หัวข้อรายงาน</h1>
      <p style="color:#605e5c;margin:0 0 12pt 0;">จัดทำโดย • วันที่ ${new Date().toLocaleDateString('th-TH', { day: 'numeric', month: 'long', year: 'numeric' })}</p>
      <h2 style="color:#1e3f73;font-size:18pt;margin:10pt 0 4pt 0;">1. บทนำ</h2>
      <p class="thai-dist">พิมพ์เนื้อหารายงานที่นี่...</p>
    </div><div class="doc-page-num">หน้า 1 / 1</div></div>`,
  },
};

// ================================================================
// Undo / Redo, one step at a time
// ================================================================
// The browser's own undo only knows what it typed itself, so every change made by the
// ribbon, the Thai layout or a picture would be skipped or undone half-way. Instead the
// document is recorded after each change settles (typing is grouped until a short
// pause), and Undo / Redo step through those records with the cursor put back.
const KeanHistory = (() => {
  const undo = [];
  const redo = [];
  let current = null;
  let saved = null;
  let timer = null;
  let restoring = false;
  const container = () => document.getElementById('pagesContainer');

  // The document without display-only additions (Thai line fill, word marks, handles).
  function clean() {
    const c = container().cloneNode(true);
    c.querySelectorAll('span.tdj').forEach((sp) => sp.replaceWith(...sp.childNodes));
    c.querySelectorAll('.tb-ui, .img-ui').forEach((n) => n.remove());
    c.querySelectorAll('.img-selected').forEach((n) => n.classList.remove('img-selected'));
    return c.innerHTML.replace(/\u200B/g, '');
  }
  function caretPos() {
    const sel = window.getSelection();
    const root = container();
    if (!sel || !sel.rangeCount || !root.contains(sel.anchorNode)) return null;
    const r = document.createRange();
    r.selectNodeContents(root);
    r.setEnd(sel.anchorNode, sel.anchorOffset);
    return r.toString().replace(/\u200B/g, '').length;
  }
  function setCaret(pos) {
    if (pos == null) return;
    const root = container();
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    let n, seen = 0;
    while ((n = w.nextNode())) {
      const vis = n.data.replace(/\u200B/g, '').length;
      if (seen + vis >= pos) {
        let k = 0, i = 0;
        for (; i < n.length && k < pos - seen; i++) if (n.data[i] !== '\u200B') k++;
        const el = n.parentElement?.closest('[contenteditable="true"]');
        el?.focus({ preventScroll: true });
        const r = document.createRange();
        r.setStart(n, i);
        r.collapse(true);
        const sel = window.getSelection();
        sel.removeAllRanges();
        sel.addRange(r);
        n.parentElement?.scrollIntoView({ block: 'nearest' });
        return;
      }
      seen += vis;
    }
  }
  function record() {
    clearTimeout(timer);
    timer = null;
    if (restoring || !container() || $('#editorShell').hidden) return;
    const html = clean();
    if (current && html === current.html) { current.caret = caretPos() ?? current.caret; return; }
    if (current) {
      undo.push(current);
      if (undo.length > 100) undo.shift();
      redo.length = 0;
    }
    current = { html, caret: caretPos() };
  }
  function apply(state) {
    restoring = true;
    container().innerHTML = state.html;
    $$('.doc-page-inner').forEach((el) => el.setAttribute('contenteditable', 'true'));
    setCaret(state.caret);
    updateStats();
    ThaiLayout.schedule(30);
    // Let the layout's own changes pass before recording again.
    setTimeout(() => { restoring = false; }, 60);
  }
  const H = {
    reset() {
      undo.length = 0;
      redo.length = 0;
      current = { html: clean(), caret: 0 };
      saved = current.html;
    },
    schedule(ms = 500) {
      if (restoring) return;
      clearTimeout(timer);
      timer = setTimeout(record, ms);
    },
    undo() {
      record();
      if (!undo.length) return showToast('ไม่มีรายการให้เลิกทำ');
      redo.push(current);
      current = undo.pop();
      apply(current);
    },
    redo() {
      record();
      if (!redo.length) return showToast('ไม่มีรายการให้ทำซ้ำ');
      undo.push(current);
      current = redo.pop();
      apply(current);
    },
    markSaved() { record(); saved = current ? current.html : clean(); },
    isDirty() { return !$('#editorShell').hidden && saved != null && clean() !== saved; },
  };
  return H;
})();

function openEditor(title, html, customMargins) {
  $('#startScreen').hidden = true;
  $('#editorShell').hidden = false;
  $('#docTitle').value = title;
  $('#pagesContainer').innerHTML = html;
  // Save goes back to the file just opened; anything else asks where the first time.
  IngUnApp.path = IngUnApp.takeOpened();
  // A new or recent document has no original .docx behind it; handleOpenFile sets one.
  KeanDoc.forgetSource();
  applyMargins(customMargins || margins);
  $$('.doc-page-inner').forEach((el) => {
    el.setAttribute('contenteditable', 'true');
    if ($('#chkGridlines').checked) el.classList.add('gridlines');
    if ($('#chkParaMarks').checked) el.classList.add('para-marks');
  });
  updateStats();
  renderComments();
  const firstEdit = $('.doc-page-inner');
  if (firstEdit) firstEdit.focus();
  ThaiLayout.schedule(50);
  KeanHistory.reset();
}

function goHome() {
  saveRecent($('#docTitle').value.trim() || 'Document1', $('#pagesContainer').innerHTML);
  $('#editorShell').hidden = true;
  $('#startScreen').hidden = false;
  setGreeting();
  renderRecents();
}

$$('.tpl-card').forEach((c) =>
  c.addEventListener('click', () => {
    const t = TEMPLATES[c.dataset.tpl] || TEMPLATES.blank;
    openEditor(t.title, t.html, t.margins);
  })
);
$$('.snav-btn[data-snav]').forEach((b) =>
  b.addEventListener('click', () => {
    $$('.snav-btn[data-snav]').forEach((x) => x.classList.toggle('active', x === b));
    if (b.dataset.snav === 'open') openFromComputer();
    if (b.dataset.snav === 'new') openEditor('Document1', TEMPLATES.blank.html, TEMPLATES.blank.margins);
  })
);
$$('.rectab').forEach((b) =>
  b.addEventListener('click', () => {
    activeRecTab = b.dataset.rectab;
    $$('.rectab').forEach((x) => x.classList.toggle('active', x === b));
    renderRecents();
  })
);
$('#startOpenFileBtn').addEventListener('click', () => openFromComputer());
$('#startSignInBtn').addEventListener('click', () => $('#accountModal').hidden = false);
$('#startBtnAccount').addEventListener('click', () => $('#accountModal').hidden = false);
$('#startBtnShortcuts').addEventListener('click', () => showShortcutsGuide());
$('#btnBackHome').addEventListener('click', goHome);
$('#btnFileHome').addEventListener('click', goHome);

// ================================================================
// Dual Rulers (Horizontal TOP + Vertical LEFT)
// ================================================================
function applyMargins(m) {
  margins = {
    top_cm: Math.max(0.2, Math.min(6, Number(m.top_cm) || 2.5)),
    right_cm: Math.max(0.2, Math.min(6, Number(m.right_cm) || 2.0)),
    bottom_cm: Math.max(0.0, Math.min(6, Number(m.bottom_cm) ?? 2.0)),
    left_cm: Math.max(0.2, Math.min(6, Number(m.left_cm) || 3.0)),
  };
  document.documentElement.style.setProperty('--m-top', String(margins.top_cm));
  document.documentElement.style.setProperty('--m-right', String(margins.right_cm));
  document.documentElement.style.setProperty('--m-bottom', String(margins.bottom_cm));
  document.documentElement.style.setProperty('--m-left', String(margins.left_cm));
  $('#mTop').value = margins.top_cm.toFixed(1);
  $('#mRight').value = margins.right_cm.toFixed(1);
  $('#mBot').value = margins.bottom_cm.toFixed(1);
  $('#mLeft').value = margins.left_cm.toFixed(1);
  $$('.doc-page-inner').forEach((el) => {
    el.style.padding = `${margins.top_cm}cm ${margins.right_cm}cm ${margins.bottom_cm}cm ${margins.left_cm}cm`;
  });
  buildRulers();
}

function buildRulers() {
  const flCm = getActiveFirstLineCm();
  let h = `<div class="ruler-h-inner" id="hRulerInner">`;
  h += `<div class="margin-shade" id="hShadeL" style="left:0;width:${(margins.left_cm / pageW) * 100}%"></div>`;
  h += `<div class="margin-shade" id="hShadeR" style="right:0;width:${(margins.right_cm / pageW) * 100}%"></div>`;
  for (let mm = 0; mm <= pageW * 10; mm += 5) {
    const pct = (mm / (pageW * 10)) * 100;
    const maj = mm % 10 === 0;
    h += `<div class="tick ${maj ? 'major' : ''}" style="left:${pct}%"></div>`;
    if (maj && mm > 0 && mm < pageW * 10) h += `<div class="rnum" style="left:${pct}%">${mm / 10}</div>`;
  }
  h += `<div class="ruler-handle-h" data-rdrag="left" style="left:${(margins.left_cm / pageW) * 100}%" data-tip="กั้นหน้าซ้าย (${margins.left_cm.toFixed(1)} ซม.) — ลากเพื่อปรับระยะขอบกระดาษด้านซ้าย"></div>`;
  h += `<div class="ruler-handle-h firstline" data-rdrag="firstline" style="left:${((margins.left_cm + flCm) / pageW) * 100}%" data-tip="ย่อหน้าบรรทัดแรก (${flCm.toFixed(1)} ซม.) — ลากเพื่อตั้งระยะเยื้องบรรทัดแรกของย่อหน้า"></div>`;
  h += `<div class="ruler-handle-h" data-rdrag="right" style="left:${((pageW - margins.right_cm) / pageW) * 100}%" data-tip="กั้นหน้าขวา (${margins.right_cm.toFixed(1)} ซม.) — ลากเพื่อปรับระยะขอบกระดาษด้านขวา"></div>`;
  h += `</div>`;
  $('#hRuler').innerHTML = h;

  let v = `<div class="vmargin-shade" id="vShadeT" style="top:0;height:${(margins.top_cm / pageH) * 100}%"></div>`;
  v += `<div class="vmargin-shade" id="vShadeB" style="bottom:0;height:${(margins.bottom_cm / pageH) * 100}%"></div>`;
  for (let mm = 0; mm <= pageH * 10; mm += 5) {
    const pct = (mm / (pageH * 10)) * 100;
    const maj = mm % 10 === 0;
    v += `<div class="vt ${maj ? 'major' : ''}" style="top:${pct}%"></div>`;
    if (maj && mm > 0 && mm < pageH * 10) v += `<div class="vnum" style="top:${pct}%">${mm / 10}</div>`;
  }
  v += `<div class="ruler-handle-v" data-rdrag="top" style="top:${(margins.top_cm / pageH) * 100}%" data-tip="ขอบบน (${margins.top_cm.toFixed(1)} ซม.) — ลากเพื่อปรับระยะขอบบนของกระดาษ"></div>`;
  v += `<div class="ruler-handle-v" data-rdrag="bottom" style="top:${((pageH - margins.bottom_cm) / pageH) * 100}%" data-tip="ขอบล่าง (${margins.bottom_cm.toFixed(1)} ซม.) — ลากเพื่อปรับระยะขอบล่างของกระดาษ"></div>`;
  $('#vRuler').innerHTML = v;

  bindRulerDragHandles();
  requestAnimationFrame(syncVerticalRuler);
}

function getActiveVisiblePage() {
  const pages = $$('.doc-page');
  if (!pages.length) return null;
  const area = $('#canvasArea');
  const midY = area.getBoundingClientRect().top + area.clientHeight * 0.38;
  let active = pages[0];
  let cur = 1;
  if ($('#pagesContainer').classList.contains('multi-page')) {
    // Pages side by side: the ruler follows the page with the cursor, else the first
    // page in view.
    const n = window.getSelection()?.anchorNode;
    const caretPage = n && (n.nodeType === 1 ? n : n.parentElement)?.closest?.('.doc-page');
    const top = area.getBoundingClientRect().top;
    const idx = caretPage && pages.includes(caretPage)
      ? pages.indexOf(caretPage)
      : Math.max(0, pages.findIndex((pg) => pg.getBoundingClientRect().bottom > top + 10));
    active = pages[idx];
    cur = idx + 1;
  } else {
    pages.forEach((pg, idx) => {
      const r = pg.getBoundingClientRect();
      if (r.top <= midY) { active = pg; cur = idx + 1; }
    });
  }
  if (pages.length > 0) $('#sbPage').textContent = `หน้า ${cur} จาก ${pages.length}`;
  return active;
}

// Sync BOTH Horizontal & Vertical Rulers pixel-for-pixel to the zoomed A4 page!
function syncVerticalRuler() {
  const pg = getActiveVisiblePage();
  if (!pg) return;
  const pgRect = pg.getBoundingClientRect();

  const hBox = $('#hRuler')?.getBoundingClientRect();
  const hInner = $('#hRulerInner');
  if (hBox && hInner && pgRect.width > 20) {
    hInner.style.left = `${pgRect.left - hBox.left}px`;
    hInner.style.width = `${pgRect.width}px`;
  }

  const vBox = $('#vRulerWrap')?.getBoundingClientRect();
  const vEl = $('#vRuler');
  if (vBox && vEl && pgRect.height > 20) {
    vEl.style.top = `${pgRect.top - vBox.top}px`;
    vEl.style.height = `${pgRect.height}px`;
    vEl.style.transform = 'none';
  }
}
$('#canvasArea').addEventListener('scroll', syncVerticalRuler);
window.addEventListener('resize', syncVerticalRuler);

function getActiveFirstLineCm() {
  const p = lastActivePara;
  if (!p) return 0;
  const ti = parseFloat(getComputedStyle(p).textIndent) || 0;
  return Math.max(-5, Math.min(14, ti / 37.795));
}

function bindRulerDragHandles() {
  $$('[data-rdrag]').forEach((handle) => {
    handle.style.touchAction = 'none';
    handle.addEventListener('pointerdown', (ev) => {
      ev.preventDefault();
      ev.stopPropagation();
      const kind = handle.dataset.rdrag;
      const pg = getActiveVisiblePage();
      if (!pg) return;
      const pgRect = pg.getBoundingClientRect();
      const guideV = $('#rulerGuideV');
      const guideH = $('#rulerGuideH');

      const onMove = (me) => {
        if (kind === 'left' || kind === 'right' || kind === 'firstline') {
          guideV.hidden = false;
          const clampedX = Math.max(pgRect.left + 8, Math.min(pgRect.right - 8, me.clientX));
          guideV.style.left = `${clampedX}px`;
          const cmFromLeft = ((clampedX - pgRect.left) / pgRect.width) * pageW;
          if (kind === 'left') {
            margins.left_cm = Math.round(Math.max(0.4, Math.min(pageW - margins.right_cm - 3, cmFromLeft)) * 10) / 10;
            handle.style.left = `${(margins.left_cm / pageW) * 100}%`;
            $('#hShadeL').style.width = `${(margins.left_cm / pageW) * 100}%`;
          } else if (kind === 'right') {
            const cmFromRight = pageW - cmFromLeft;
            margins.right_cm = Math.round(Math.max(0.4, Math.min(pageW - margins.left_cm - 3, cmFromRight)) * 10) / 10;
            handle.style.left = `${((pageW - margins.right_cm) / pageW) * 100}%`;
            $('#hShadeR').style.width = `${(margins.right_cm / pageW) * 100}%`;
          } else if (kind === 'firstline') {
            const flCm = Math.round(Math.max(-3, Math.min(12, cmFromLeft - margins.left_cm)) * 10) / 10;
            handle.style.left = `${((margins.left_cm + flCm) / pageW) * 100}%`;
            getTargetBlocks().forEach((b) => { b.style.textIndent = `${(flCm * 28.3465).toFixed(1)}pt`; });
          }
        } else {
          guideH.hidden = false;
          const clampedY = Math.max(pgRect.top + 8, Math.min(pgRect.bottom - 8, me.clientY));
          guideH.style.top = `${clampedY}px`;
          const cmFromTop = ((clampedY - pgRect.top) / pgRect.height) * pageH;
          if (kind === 'top') {
            margins.top_cm = Math.round(Math.max(0.3, Math.min(8, cmFromTop)) * 10) / 10;
            handle.style.top = `${(margins.top_cm / pageH) * 100}%`;
            $('#vShadeT').style.height = `${(margins.top_cm / pageH) * 100}%`;
          } else if (kind === 'bottom') {
            const cmFromBot = pageH - cmFromTop;
            margins.bottom_cm = Math.round(Math.max(0.2, Math.min(8, cmFromBot)) * 10) / 10;
            handle.style.top = `${((pageH - margins.bottom_cm) / pageH) * 100}%`;
            $('#vShadeB').style.height = `${(margins.bottom_cm / pageH) * 100}%`;
          }
        }
      };

      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        window.removeEventListener('pointercancel', onUp);
        guideV.hidden = true;
        guideH.hidden = true;
        if (kind !== 'firstline') {
          applyMargins(margins);
          showToast(`ปรับระยะขอบตามไม้บรรทัดแล้ว: ซ้าย ${margins.left_cm} • ขวา ${margins.right_cm} • บน ${margins.top_cm} • ล่าง ${margins.bottom_cm} ซม.`);
        } else {
          buildRulers();
          showToast('ปรับระยะย่อหน้าบรรทัดแรกตามไม้บรรทัดแล้ว');
        }
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
      window.addEventListener('pointercancel', onUp);
    });
  });
}

// Track active selection & block inside editor so Ribbon dropdowns/inputs work reliably on inline-styled .docx!
let savedRange = null;
let lastActivePara = null;

function captureEditorSelection() {
  const sel = window.getSelection();
  if (!sel || !sel.rangeCount) return;
  const r = sel.getRangeAt(0);
  const node = r.commonAncestorContainer.nodeType === 1 ? r.commonAncestorContainer : r.commonAncestorContainer.parentElement;
  if (!node || !node.closest?.('.doc-page-inner')) return;
  savedRange = r.cloneRange();
  const anchorEl = sel.anchorNode?.nodeType === 1 ? sel.anchorNode : sel.anchorNode?.parentElement;
  const blk = anchorEl?.closest?.('p, h1, h2, h3, li');
  if (blk) lastActivePara = blk;
}

function restoreEditorSelection() {
  if (!savedRange) return;
  const sel = window.getSelection();
  sel.removeAllRanges();
  sel.addRange(savedRange);
}

function getTargetBlocks() {
  const allBlocks = $$('.doc-page-inner p, .doc-page-inner h1, .doc-page-inner h2, .doc-page-inner li');
  if (savedRange && !savedRange.collapsed) {
    const hit = allBlocks.filter((b) => {
      try { return savedRange.intersectsNode(b); } catch { return false; }
    });
    if (hit.length) return hit;
  }
  if (lastActivePara && document.body.contains(lastActivePara)) return [lastActivePara];
  return [];
}

// ---- Character formatting, as in Word -------------------------------------------
// A font or size applies to the selected text only. With no selection it applies to
// the word under the cursor, or, between words, to what is typed next. Paragraphs and
// the rest of the document keep their own formatting.
const WORDS = typeof Intl !== 'undefined' && Intl.Segmenter ? new Intl.Segmenter('th', { granularity: 'word' }) : null;
const RUN_SKIP = '.tb-ui, .doc-tab, .doc-float-img, .doc-float-line';

function inDocument(node) {
  const el = node && (node.nodeType === 1 ? node : node.parentElement);
  return !!el?.closest?.('.doc-page-inner');
}

function wordRangeAt(range) {
  const t = range.startContainer;
  if (!WORDS || t.nodeType !== 3) return null;
  const o = range.startOffset;
  for (const sg of WORDS.segment(t.data)) {
    const end = sg.index + sg.segment.length;
    if (sg.isWordLike && o > sg.index && o < end) {
      const r = document.createRange();
      r.setStart(t, sg.index);
      r.setEnd(t, end);
      return r;
    }
  }
  return null;
}

function textNodesInRange(range) {
  const root = range.commonAncestorContainer.nodeType === 1 ? range.commonAncestorContainer : range.commonAncestorContainer.parentNode;
  const out = [];
  const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode(n) {
      if (!n.data.length || n.parentElement?.closest(RUN_SKIP)) return NodeFilter.FILTER_REJECT;
      try { return range.intersectsNode(n) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT; } catch { return NodeFilter.FILTER_REJECT; }
    },
  });
  let n;
  while ((n = w.nextNode())) {
    if (n === range.endContainer && range.endOffset === 0) continue;
    if (n === range.startContainer && range.startOffset >= n.length) continue;
    out.push(n);
  }
  return out;
}

function applyRunStyle(prop, value) {
  restoreEditorSelection();
  const sel = window.getSelection();
  if (!sel || !sel.rangeCount || !inDocument(sel.anchorNode)) {
    showToast('วางเคอร์เซอร์หรือเลือกข้อความในเอกสารก่อน');
    return false;
  }
  // Thai distributed lines are display wrappers: give the paragraphs back their plain
  // text first (the selection is kept).
  const first = sel.getRangeAt(0);
  $$('.doc-page-inner p, .doc-page-inner h1, .doc-page-inner h2, .doc-page-inner h3, .doc-page-inner li').forEach((b) => {
    try { if (first.intersectsNode(b)) ThaiLayout.release(b); } catch { /* detached */ }
  });
  let range = sel.getRangeAt(0);
  const wasCollapsed = range.collapsed;
  if (wasCollapsed) {
    const word = wordRangeAt(range);
    if (!word) {
      // Between words: what is typed next takes the new format.
      const span = document.createElement('span');
      span.style[prop] = value;
      span.textContent = '\u200B';
      range.insertNode(span);
      const r = document.createRange();
      r.setStart(span.firstChild, 1);
      r.collapse(true);
      sel.removeAllRanges();
      sel.addRange(r);
      savedRange = r.cloneRange();
      return true;
    }
    range = word;
  }
  const caret = wasCollapsed ? { node: sel.anchorNode, offset: sel.anchorOffset } : null;
  const nodes = textNodesInRange(range);
  if (!nodes.length) return false;
  const done = [];
  nodes.forEach((t) => {
    let node = t;
    if (node === range.endContainer && range.endOffset < node.length) node.splitText(range.endOffset);
    if (node === range.startContainer && range.startOffset > 0) {
      node = node.splitText(range.startOffset);
      if (caret && caret.node === t && caret.offset >= range.startOffset) { caret.node = node; caret.offset -= range.startOffset; }
    }
    let span = node.parentElement;
    const solo = span && span.tagName === 'SPAN' && span.childNodes.length === 1
      && !span.classList.contains('tdj') && !span.classList.contains('doc-tab') && !span.classList.contains('doc-float-txbx');
    if (!solo) {
      span = document.createElement('span');
      node.parentNode.insertBefore(span, node);
      span.appendChild(node);
    }
    span.style[prop] = value;
    done.push(node);
  });
  const r = document.createRange();
  if (caret && caret.node.isConnected) {
    r.setStart(caret.node, Math.min(caret.offset, caret.node.length));
    r.collapse(true);
  } else {
    r.setStartBefore(done[0]);
    r.setEndAfter(done[done.length - 1]);
  }
  sel.removeAllRanges();
  sel.addRange(r);
  savedRange = r.cloneRange();
  ThaiLayout.schedule(80);
  $('#pagesContainer').dispatchEvent(new Event('input', { bubbles: true }));
  return true;
}

// Live Ribbon Inspector: reflect actual font family, exact pt size, line-height, B/I/U & alignment at cursor!
function syncRibbonFromCursor() {
  captureEditorSelection();
  const sel = window.getSelection();
  if (!sel || !sel.anchorNode) return;
  const el = sel.anchorNode.nodeType === 1 ? sel.anchorNode : sel.anchorNode.parentElement;
  if (!el || !el.closest?.('.doc-page-inner')) return;
  const cs = getComputedStyle(el);
  const px = parseFloat(cs.fontSize);
  if (!isNaN(px) && px > 0 && document.activeElement !== $('#fontSize')) {
    const pt = Math.round((px * 0.75) * 2) / 2;
    $('#fontSize').value = String(pt);
  }
  const ffRaw = (cs.fontFamily || '').split(',')[0].replace(/['"]/g, '').trim();
  if (ffRaw && document.activeElement !== $('#fontFamily')) {
    const opt = [...$('#fontFamily').options].find(
      (o) => o.value.toLowerCase() === ffRaw.toLowerCase() || (ffRaw.includes('SarabunIT') && o.value.includes('SarabunIT'))
    );
    if (opt) $('#fontFamily').value = opt.value;
  }
  if (lastActivePara && document.activeElement !== $('#lineSpacing')) {
    const pcs = getComputedStyle(lastActivePara);
    const lhPx = parseFloat(pcs.lineHeight);
    const fsPx = parseFloat(pcs.fontSize) || 21.33;
    if (!isNaN(lhPx) && lhPx > 0) {
      const ratio = lhPx / fsPx;
      let best = $('#lineSpacing').options[0].value;
      let bestDiff = 99;
      for (const o of $('#lineSpacing').options) {
        const d = Math.abs(parseFloat(o.value) - ratio);
        if (d < bestDiff) { bestDiff = d; best = o.value; }
      }
      $('#lineSpacing').value = best;
    }
    const flHandle = $('[data-rdrag="firstline"]');
    if (flHandle) {
      const flCm = getActiveFirstLineCm();
      flHandle.style.left = `${((margins.left_cm + flCm) / pageW) * 100}%`;
    }
  }
  const isBold = parseInt(cs.fontWeight, 10) >= 600 || cs.fontWeight === 'bold';
  const isItalic = cs.fontStyle === 'italic';
  const isUnder = (cs.textDecorationLine || '').includes('underline') || cs.borderBottomStyle === 'dotted';
  $('[data-cmd="bold"]')?.classList.toggle('active', isBold);
  $('[data-cmd="italic"]')?.classList.toggle('active', isItalic);
  $('[data-cmd="underline"]')?.classList.toggle('active', isUnder);
  if (lastActivePara) {
    const jc = lastActivePara.dataset.jc || (lastActivePara.classList.contains('thai-dist') ? 'thaiDistribute' : '');
    $('#btnThaiDist')?.classList.toggle('active', jc === 'thaiDistribute' || jc === 'distribute');
  }
}
document.addEventListener('selectionchange', syncRibbonFromCursor);

// ================================================================
// Document Stats / Collection / Open / Save / Native Print
// ================================================================
function getAllText() {
  return $$('.doc-page-inner').map((el) => el.innerText || '').join('\n');
}

function updateStats() {
  const pages = $$('.doc-page');
  const txt = getAllText().trim();
  const words = txt ? txt.split(/\s+/).filter(Boolean).length : 0;
  $('#sbPage').textContent = `หน้า 1 จาก ${pages.length}`;
  $('#sbWords').textContent = `${words.toLocaleString('th-TH')} คำ`;
  const headings = $$('.doc-page-inner h1, .doc-page-inner h2, .doc-page-inner b');
  $('#navList').innerHTML = headings.slice(0, 30).map((el) => {
    const t = (el.innerText || '').trim();
    return t.length >= 2 && t.length <= 60 ? `<div class="nav-item">${escapeHtml(t)}</div>` : '';
  }).join('') || '<div class="nav-item">ยังไม่มีหัวข้อ</div>';
}

function collectDoc() {
  return KeanDoc.collect({
    title: $('#docTitle').value.trim() || 'Document1',
    author: cloudUser?.name || 'IngUn Kean User',
    margins,
    sarabunType: $('#sbSarabun').textContent,
  });
}

// Word files use TH Sarabun; without it on this device, lines break in other places
// than in Word (the font is narrower than the fallback). Tell the user once per file.
function warnIfThaiFontMissing() {
  // office-tools.js lists every font of the document that this device lacks.
  if (window.KeanOfficeTools) KeanOfficeTools.checkDocumentFonts();
}

// On a computer the system's Open dialog is used, so the file's place is known and Save
// writes back to it (ingun-app.js); elsewhere the browser's file picker.
async function openFromComputer() {
  if (!IngUnApp.desktop) return $('#fileInput').click();
  try {
    const file = await IngUnApp.open('เอกสาร Word', ['docx', 'doc', 'docm', 'dotx', 'dotm', 'txt']);
    if (file) await handleOpenFile(file);
    IngUnApp.takeOpened(); // if the file could not be shown, the next document has no file
  } catch (e) {
    showToast(`เปิดไฟล์ไม่สำเร็จ: ${e}`);
  }
}

async function handleOpenFile(file) {
  if (!file) return;
  const ext = (file.name.split('.').pop() || '').toLowerCase();
  const buf = new Uint8Array(await file.arrayBuffer());
  const title = file.name.replace(/\.[^.]+$/, '');
  if (ext === 'txt') {
    const html = new TextDecoder().decode(buf).split(/\n+/).map((l) => `<p>${escapeHtml(l)}</p>`).join('');
    openEditor(title, `<div class="doc-page" data-page="1"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true">${html}</div><div class="doc-page-num">หน้า 1 / 1</div></div>`);
    saveRecent(title, $('#pagesContainer').innerHTML, file.name);
    return;
  }
  if (!(await KeanEngine.available())) return showToast('เปิดไฟล์ Word ได้ในแอป IngUn Kean หรือผ่านเว็บ IngUn Office');
  const b64 = b64FromBytes(buf);
  if (ext === 'doc') {
    const info = await engine('legacy_inspect_base64', { extension: ext, base64Data: b64 });
    const html = (info.extracted_strings || []).map((s) => `<p>${escapeHtml(s)}</p>`).join('');
    openEditor(title, `<div class="doc-page" data-page="1"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true">${html}</div><div class="doc-page-num">หน้า 1 / 1</div></div>`);
    showToast(`ตรวจไฟล์ .doc รุ่นเก่าแล้ว (${info.container_type})`);
    return;
  }
  try {
    const doc = await engine('kean_import_docx', { base64Data: b64 });
    openEditor(title, doc.rendered_html || TEMPLATES.blank.html, doc.margins);
    // Keep the original file: saving rewrites only what was edited.
    KeanDoc.markOpened($('#pagesContainer'), b64);
    ThaiLayout.schedule(50);
    warnIfThaiFontMissing();
    $('#sbSarabun').textContent = doc.sarabun_type || 'เอกสารทั่วไป';
    const banner = $('#importBanner');
    banner.hidden = false;
    banner.innerHTML = `<span>✅ <b>${escapeHtml(file.name)}</b> <span class="sarabun-badge">${escapeHtml(doc.sarabun_type || '')}</span> • ${doc.garuda_detected ? '🦅 พบตราครุฑ' : ''} • ${doc.image_count || 0} รูป • ${doc.tables?.length || 0} ตาราง</span><button class="rbtn-sm" onclick="this.parentElement.hidden=true">✕</button>`;
    saveRecent(title, $('#pagesContainer').innerHTML, file.name);
    showToast(`เปิด ${file.name} สำเร็จ`);
  } catch (e) {
    showToast(`เปิดไฟล์ไม่สำเร็จ: ${e}`);
  }
}

async function saveDocx(saveAs = false) {
  const doc = collectDoc();
  saveRecent(doc.title, $('#pagesContainer').innerHTML, 'บันทึกในเครื่อง');
  if (!(await KeanEngine.available())) { showToast('บันทึกในรายการล่าสุดแล้ว (ส่งออก .docx ได้ในแอปหรือผ่านเว็บ IngUn Office)'); return false; }
  try {
    const b64 = await engine('kean_export_docx', { doc });
    if (IngUnApp.desktop) {
      // Back to the file that is open (or, the first time, where the user chooses).
      const dest = await IngUnApp.save({ title: doc.title, kind: 'docx', base64: b64, saveAs });
      if (!dest) return false;
      $('#docTitle').value = IngUnApp.titleFromPath(dest);
      showToast(`บันทึกแล้วที่ ${dest}`);
    } else if (saveAs && invoke) {
      const dest = await invoke('kean_save_file_dialog', { filename: `${doc.title}.docx`, base64Data: b64 });
      showToast(`บันทึกแล้วที่ ${dest}`);
    } else {
      downloadBase64(b64, `${doc.title}.docx`, 'application/vnd.openxmlformats-officedocument.wordprocessingml.document');
      showToast('บันทึก .docx สำเร็จ');
    }
    $('#saveStatus').textContent = 'บันทึกแล้ว';
    KeanHistory.markSaved();
    return true;
  } catch (e) {
    showToast(`บันทึกไม่สำเร็จ: ${e}`);
    return false;
  }
}

// Print and Export PDF both go through the webview's own print engine (ingun-print.js),
// so the PDF and the paper show exactly what is on screen.
function printJob() {
  const doc = collectDoc();
  return {
    title: doc.title,
    page: { width: `${pageW}cm`, height: `${pageH}cm`, margin: '0' },
    build() {
      const pages = $$('#pagesContainer .doc-page');
      if (!pages.length) { showToast('ยังไม่มีหน้าเอกสาร'); return null; }
      const box = document.createElement('div');
      pages.forEach((pg) => {
        const c = pg.cloneNode(true);
        c.classList.add('ip-page');
        c.style.width = `${pageW}cm`;
        // A page that fits its sheet prints as exactly one sheet (rounding must not
        // push a sliver onto a blank extra sheet); a longer page runs on.
        if (pg.offsetHeight <= (pageH * 96) / 2.54 + 2) {
          c.style.minHeight = '0';
          c.style.height = `calc(${pageH}cm - 1px)`;
        } else c.style.minHeight = `${pageH}cm`;
        c.querySelectorAll('.doc-page-inner').forEach((el) => el.classList.remove('gridlines', 'para-marks'));
        // Screen-only helpers (textbox handles, selection marks) stay off the paper.
        c.querySelectorAll(".tb-ui, .resize-handle").forEach((el) => el.remove());
        box.appendChild(c);
      });
      return box;
    },
  };
}

async function exportPdf() {
  try {
    const out = await IngUnPrint.exportPdf(printJob());
    if (out === 'print') showToast('เลือก “บันทึกเป็น PDF” ในหน้าพิมพ์ แล้วเลือกที่บันทึก');
    else if (out) showToast(`บันทึก PDF แล้วที่ ${out}`);
  } catch (e) {
    showToast(`ส่งออก PDF ไม่สำเร็จ: ${e}`);
  }
}

async function printDocument() {
  try {
    await IngUnPrint.print(printJob());
  } catch (e) {
    showToast(`สั่งพิมพ์ไม่สำเร็จ: ${e}`);
  }
}

// ================================================================
// Ribbon Controls & ALL Working Word Features
// ================================================================
$$('.rtab').forEach((b) =>
  b.addEventListener('click', () => {
    $('#tblPickerPop').hidden = true;
    $$('.rtab').forEach((x) => x.classList.toggle('active', x === b));
    $$('.rpanel').forEach((p) => p.classList.toggle('active', p.dataset.panel === b.dataset.tab));
  })
);

// Toggle borders on the table at cursor (just like Word's Borders button!)
$('#btnTableBordersToggle').addEventListener('click', () => {
  const node = window.getSelection()?.anchorNode;
  const el = node?.nodeType === 1 ? node : node?.parentElement;
  const tbl = el?.closest?.('table');
  if (!tbl) return showToast('วางเคอร์เซอร์ในตารางที่ต้องการเปิด/ปิดเส้นขอบก่อน');
  const noborder = tbl.classList.toggle('doc-table-noborder');
  tbl.querySelectorAll('td, th').forEach((cell) => {
    cell.style.border = noborder ? 'none' : '1px solid #475569';
  });
  showToast(noborder ? 'ซ่อนเส้นขอบตารางแล้ว (ไม่มีเส้นขอบ)' : 'แสดงเส้นขอบตารางแล้ว');
});

function applyExactSize(pt) {
  const n = Math.max(1, Math.min(1638, Number(pt) || 16));
  $('#fontSize').value = String(n);
  applyRunStyle('fontSize', `${n}pt`);
}
$('#fontSize').addEventListener('change', (e) => applyExactSize(e.target.value));
$('#btnFontGrow').addEventListener('click', () => applyExactSize((parseFloat($('#fontSize').value) || 16) + 1));
$('#btnFontShrink').addEventListener('click', () => applyExactSize((parseFloat($('#fontSize').value) || 16) - 1));

$('#fontFamily').addEventListener('change', (e) => {
  const ff = `'${e.target.value}','TH SarabunIT๙','TH SarabunPSK','Sarabun',sans-serif`;
  applyRunStyle('fontFamily', ff);
});

$('#lineSpacing').addEventListener('change', (e) => {
  const lh = e.target.value;
  restoreEditorSelection();
  const targets = getTargetBlocks();
  targets.forEach((b) => { b.style.lineHeight = lh; });
  ThaiLayout.schedule(80);
  showToast(`ปรับระยะห่างระหว่างบรรทัดเป็น ${lh} เท่า (${targets.length} ย่อหน้า)`);
});

let paraAfterStep = 0;
$('#btnParaSpaceAfter').addEventListener('click', () => {
  const steps = [0, 6, 12];
  paraAfterStep = (paraAfterStep + 1) % steps.length;
  const pt = steps[paraAfterStep];
  restoreEditorSelection();
  getTargetBlocks().forEach((b) => { b.style.marginBottom = `${pt}pt`; });
  showToast(`ระยะห่างหลังย่อหน้า: ${pt} pt`);
});

$('#textColor').addEventListener('input', (e) => { restoreEditorSelection(); document.execCommand('foreColor', false, e.target.value); });
$('#hiliteColor').addEventListener('input', (e) => { restoreEditorSelection(); document.execCommand('hiliteColor', false, e.target.value); });
$$('[data-cmd]').forEach((b) => b.addEventListener('click', () => {
  restoreEditorSelection();
  const cmd = b.dataset.cmd;
  if (cmd === 'indent' || cmd === 'outdent') {
    const delta = cmd === 'indent' ? 18 : -18;
    getTargetBlocks().forEach((blk) => {
      const cur = (parseFloat(blk.style.paddingLeft) || 0) + delta;
      blk.style.paddingLeft = `${Math.max(0, cur)}pt`;
    });
    return;
  }
  document.execCommand(cmd, false, null);
  syncRibbonFromCursor();
}));
$('#btnDottedU').addEventListener('click', () => {
  const sel = window.getSelection();
  if (!sel || sel.isCollapsed) return showToast('ลากคลุมข้อความก่อนใส่เส้นประ');
  document.execCommand('insertHTML', false, `<span style="border-bottom:1px dotted #323130;">${escapeHtml(sel.toString())}</span>`);
});
$('#btnCaseToggle').addEventListener('click', () => {
  const sel = window.getSelection();
  if (!sel || sel.isCollapsed) return showToast('คลุมข้อความก่อนเปลี่ยนพิมพ์ใหญ่/เล็ก');
  const t = sel.toString();
  document.execCommand('insertText', false, t === t.toUpperCase() ? t.toLowerCase() : t.toUpperCase());
});
$('#btnSortLines').addEventListener('click', () => {
  const p = $('.doc-page-inner');
  if (!p) return;
  const items = [...p.querySelectorAll('p')];
  if (items.length < 2) return showToast('ต้องมีอย่างน้อย 2 ย่อหน้า');
  items.sort((a, b) => a.innerText.localeCompare(b.innerText, 'th'));
  items.forEach((el) => p.appendChild(el));
  showToast('เรียงลำดับย่อหน้า ก–ฮ / A–Z แล้ว');
});
$('#btnFmtPainter').addEventListener('click', () => {
  if (!formatPainterStyle) {
    const node = window.getSelection()?.anchorNode?.parentElement;
    if (!node) return showToast('วางเคอร์เซอร์บนข้อความต้นแบบก่อน');
    const cs = getComputedStyle(node);
    formatPainterStyle = { color: cs.color, fontWeight: cs.fontWeight, fontStyle: cs.fontStyle, fontSize: cs.fontSize, fontFamily: cs.fontFamily };
    $('#btnFmtPainter').classList.add('active');
    showToast('คัดลอกรูปแบบแล้ว — คลุมข้อความปลายทางแล้วกดอีกครั้งเพื่อวางรูปแบบ');
  } else {
    const sel = window.getSelection();
    if (sel && !sel.isCollapsed) {
      document.execCommand('insertHTML', false, `<span style="color:${formatPainterStyle.color};font-weight:${formatPainterStyle.fontWeight};font-style:${formatPainterStyle.fontStyle};font-size:${formatPainterStyle.fontSize};font-family:${formatPainterStyle.fontFamily};">${escapeHtml(sel.toString())}</span>`);
    }
    formatPainterStyle = null;
    $('#btnFmtPainter').classList.remove('active');
    showToast('วางรูปแบบเรียบร้อย');
  }
});

function applyAlignment(align) {
  restoreEditorSelection();
  const targets = getTargetBlocks();
  // data-jc carries Word's exact alignment to the saved file: justify (both) and
  // Thai distributed (thaiDistribute) look alike on screen but are different in Word.
  const JC = { left: 'left', center: 'center', right: 'right', justify: 'both', thai: 'thaiDistribute' };
  targets.forEach((p) => {
    ThaiLayout.release(p);
    p.classList.remove('thai-dist');
    p.style.textJustify = '';
    p.dataset.jc = JC[align] || 'left';
    if (align === 'thai') {
      p.classList.add('thai-dist');
      p.style.textAlign = 'justify';
    } else {
      p.style.textAlign = align;
    }
  });
  ThaiLayout.schedule(50);
  $('#btnThaiDist').classList.toggle('active', align === 'thai');
  $$('[data-align]').forEach((x) => x.classList.toggle('active', x.dataset.align === align));
}
$$('[data-align]').forEach((b) => b.addEventListener('click', () => applyAlignment(b.dataset.align)));
$('#btnThaiDist').addEventListener('click', () => {
  const willOn = !$('#btnThaiDist').classList.contains('active');
  applyAlignment(willOn ? 'thai' : 'left');
  showToast(willOn ? 'จัดคำกระจายแบบไทยแล้ว' : 'ยกเลิกจัดคำกระจายแบบไทย');
});
$$('.style-card').forEach((c) => c.addEventListener('click', () => {
  $$('.style-card').forEach((x) => x.classList.remove('active'));
  c.classList.add('active');
  const s = c.dataset.style;
  if (s === 'court17') applyExactSize(17);
  else if (s === 'normal') applyExactSize(16);
  else if (s === 'h1') document.execCommand('insertHTML', false, `<h1 style="color:#2b579a;font-size:20pt;margin:8pt 0 3pt 0;">หัวเรื่อง 1</h1>`);
  else if (s === 'h2') document.execCommand('insertHTML', false, `<h2 style="color:#1e3f73;font-size:17pt;margin:6pt 0 2pt 0;">หัวเรื่อง 2</h2>`);
  else if (s === 'title') document.execCommand('insertHTML', false, `<p style="font-size:26pt;font-weight:700;text-align:center;">ชื่อเรื่อง</p>`);
  else if (s === 'memo') document.execCommand('insertHTML', false, `<p style="font-size:29pt;font-weight:700;text-align:center;">บันทึกข้อความ</p>`);
}));

// Interactive 6x5 Table Picker (body-level fixed popover)
(function initTablePicker() {
  const pop = $('#tblPickerPop');
  let html = '<div class="tp-grid">';
  for (let r = 1; r <= 5; r++) for (let c = 1; c <= 6; c++) html += `<div class="tp-cell" data-r="${r}" data-c="${c}"></div>`;
  html += '</div><div class="tp-lbl" id="tpLbl">เลือกขนาดตาราง</div>';
  pop.innerHTML = html;
  $('#btnTablePicker').addEventListener('click', (e) => {
    e.stopPropagation();
    if (!pop.hidden) { pop.hidden = true; return; }
    const rect = $('#btnTablePicker').getBoundingClientRect();
    pop.style.top = `${rect.bottom + 4}px`;
    pop.style.left = `${Math.max(8, rect.left)}px`;
    pop.hidden = false;
  });
  document.addEventListener('click', (e) => {
    if (!pop.hidden && !pop.contains(e.target) && e.target !== $('#btnTablePicker')) {
      pop.hidden = true;
    }
  });
  pop.querySelectorAll('.tp-cell').forEach((cell) => {
    cell.addEventListener('mouseenter', () => {
      const rr = Number(cell.dataset.r), cc = Number(cell.dataset.c);
      pop.querySelectorAll('.tp-cell').forEach((x) => x.classList.toggle('hi', Number(x.dataset.r) <= rr && Number(x.dataset.c) <= cc));
      $('#tpLbl').textContent = `ตาราง ${cc} × ${rr}`;
    });
    cell.addEventListener('click', () => {
      const rr = Number(cell.dataset.r), cc = Number(cell.dataset.c);
      let t = '<table class="doc-table">';
      for (let i = 0; i < rr; i++) {
        t += '<tr>';
        for (let j = 0; j < cc; j++) t += `<td style="border:1px solid #475569;padding:4px 6px;">${i === 0 ? `<b>หัวข้อ ${j + 1}</b>` : '&nbsp;'}</td>`;
        t += '</tr>';
      }
      t += '</table>';
      document.execCommand('insertHTML', false, t);
      pop.hidden = true;
    });
  });
})();

// Insert tools
$('#btnInsertImage').addEventListener('click', () => $('#imgInput').click());
$('#imgInput').addEventListener('change', (e) => {
  const f = e.target.files?.[0];
  if (!f) return;
  const r = new FileReader();
  r.onload = () => document.execCommand('insertHTML', false, `<img src="${r.result}" style="max-width:260px;height:auto;" />`);
  r.readAsDataURL(f);
});
$('#btnInsertPage').addEventListener('click', addPage);
$('#btnInsertPageBreak').addEventListener('click', addPage);
function addPage() {
  const c = $$('.doc-page').length + 1;
  const d = document.createElement('div');
  d.className = 'doc-page';
  d.dataset.userBreak = '1'; // a page the user added: saved as a page break
  d.innerHTML = `<div class="doc-watermark" ${watermarkText ? '' : 'hidden'}>${escapeHtml(watermarkText)}</div><div class="doc-page-inner" contenteditable="true" style="padding:${margins.top_cm}cm ${margins.right_cm}cm ${margins.bottom_cm}cm ${margins.left_cm}cm"><p style="text-align:center">- ${c} -</p><p><br/></p></div><div class="doc-page-num">หน้า ${c} / ${c}</div>`;
  $('#pagesContainer').appendChild(d);
  $$('.doc-page-num').forEach((n, i) => (n.textContent = `หน้า ${i + 1} / ${c}`));
  updateStats();
}
$('#btnInsertPageNum').addEventListener('click', () => document.execCommand('insertHTML', false, `<p style="text-align:center">- ${$$('.doc-page').length} -</p>`));
$('#btnInsertTextbox').addEventListener('click', () => window.KeanTextBoxes?.insert()); // textbox-tools.js
$('#btnInsertGarudaSlot').addEventListener('click', () => document.execCommand('insertHTML', false, `<p style="text-align:center;border:1px dashed #8a8886;width:110px;margin:0 auto 8pt auto;padding:12px 0;font-size:10pt;color:#605e5c;">[ ตราครุฑ ]</p>`));
$('#btnInsertLink').addEventListener('click', () => {
  const u = prompt('กรอก URL ที่ต้องการเชื่อมโยง:', 'https://');
  if (u) document.execCommand('createLink', false, u);
});
$('#btnInsertHeader').addEventListener('click', () => {
  const t = prompt('ข้อความหัวกระดาษ:', 'ส่วนราชการ / ชื่อหน่วยงาน');
  if (t) $$('.doc-page-inner').forEach((el) => el.insertAdjacentHTML('afterbegin', `<p style="font-size:11pt;color:#605e5c;border-bottom:1px solid #edebe9;margin-bottom:6pt;">${escapeHtml(t)}</p>`));
});
$('#btnInsertFooter').addEventListener('click', () => {
  const t = prompt('ข้อความท้ายกระดาษ:', 'เอกสารจัดทำด้วย IngUn Kean');
  if (t) $$('.doc-page-inner').forEach((el) => el.insertAdjacentHTML('beforeend', `<p style="font-size:10.5pt;color:#605e5c;border-top:1px solid #edebe9;margin-top:8pt;text-align:center;">${escapeHtml(t)}</p>`));
});
$('#btnInsertDotLine').addEventListener('click', () => document.execCommand('insertHTML', false, `<span style="border-bottom:1px dotted #323130;">&emsp;&emsp;&emsp;&emsp;&emsp;&emsp;</span>`));
$('#btnInsertCheckbox').addEventListener('click', () => document.execCommand('insertText', false, '☐ '));
$('#btnInsertChecked').addEventListener('click', () => document.execCommand('insertText', false, '☑ '));
$('#btnInsertHR').addEventListener('click', () => document.execCommand('insertHTML', false, `<hr style="border:0;border-top:1px solid #323130;margin:6pt 0;"/>`));
$('#btnInsertDate').addEventListener('click', () => document.execCommand('insertText', false, new Date().toLocaleDateString('th-TH', { day: 'numeric', month: 'long', year: 'numeric' })));

// References (TOC / Footnote / ORST)
$('#btnInsertToc').addEventListener('click', () => {
  const hs = [...$$('.doc-page-inner h1, .doc-page-inner h2')].map((h, i) => `<div>${i + 1}. ${escapeHtml(h.innerText.trim())}</div>`).join('');
  if (!hs) return showToast('กรุณากำหนดสไตล์ “หัวเรื่อง 1” หรือ “หัวเรื่อง 2” ก่อนสร้างสารบัญ');
  $('.doc-page-inner')?.insertAdjacentHTML('afterbegin', `<div style="border:1px solid #d2d0ce;background:#faf9f8;padding:10px 14px;margin-bottom:12pt;"><b>สารบัญ</b>${hs}</div>`);
  showToast('สร้างสารบัญอัตโนมัติแล้ว');
});
$('#btnInsertFootnote').addEventListener('click', () => {
  const note = prompt('ข้อความเชิงอรรถ:');
  if (!note) return;
  document.execCommand('insertHTML', false, `<sup>1</sup>`);
  $('.doc-page-inner')?.insertAdjacentHTML('beforeend', `<p style="font-size:11pt;color:#605e5c;border-top:1px solid #c8c6c4;margin-top:10pt;">¹ ${escapeHtml(note)}</p>`);
});

// Mail Merge (REAL CSV!)
$('#btnInsertMergeField').addEventListener('click', () => document.execCommand('insertText', false, '{{ชื่อ}}'));
$('#btnMailMerge').addEventListener('click', () => $('#csvMergeInput').click());
$('#csvMergeInput').addEventListener('change', async (e) => {
  const f = e.target.files?.[0];
  e.target.value = '';
  if (!f) return;
  // The picker shows every file (Android hides .csv with a filter), so check here.
  if (!/\.(csv|txt)$/i.test(f.name)) return showToast('เลือกไฟล์ .csv สำหรับผสานจดหมาย');
  const text = await f.text();
  const lines = text.split(/\r?\n/).filter(Boolean);
  if (lines.length < 2) return showToast('ไฟล์ CSV ต้องมีอย่างน้อย 1 แถวหัวข้อ และ 1 แถวข้อมูล');
  const headers = lines[0].split(',').map((h) => h.trim());
  const templateHtml = $('.doc-page-inner')?.innerHTML || '';
  let pagesHtml = '';
  for (let i = 1; i < Math.min(lines.length, 31); i++) {
    const vals = lines[i].split(',');
    let body = templateHtml;
    headers.forEach((h, c) => { body = body.split(`{{${h}}}`).join(escapeHtml((vals[c] || '').trim())); });
    pagesHtml += `<div class="doc-page" data-page="${i}"><div class="doc-watermark" hidden></div><div class="doc-page-inner" contenteditable="true">${body}</div><div class="doc-page-num">หน้า ${i} / ${lines.length - 1}</div></div>`;
  }
  $('#pagesContainer').innerHTML = pagesHtml;
  updateStats();
  showToast(`ผสานจดหมายสำเร็จ ${lines.length - 1} ฉบับ`);
});

// Comments panel
function renderComments() {
  $('#commentList').innerHTML = comments.length
    ? comments.map((c, i) => `<div class="comment-card">${escapeHtml(c.text)}<small>${escapeHtml(c.author)} • ${escapeHtml(c.at)} <button class="pane-close" data-cdel="${i}">ลบ</button></small></div>`).join('')
    : '<small style="color:#605e5c">ยังไม่มีข้อคิดเห็น</small>';
  $$('[data-cdel]').forEach((b) => b.addEventListener('click', () => {
    comments.splice(Number(b.dataset.cdel), 1);
    localStorage.setItem('ingun_kean_comments', JSON.stringify(comments));
    renderComments();
  }));
}
function toggleComments() { $('#commentPane').classList.toggle('collapsed'); }
['#btnToggleComments', '#btnInsertComment', '#btnAddCommentReview'].forEach((id) => $(id).addEventListener('click', () => { $('#commentPane').classList.remove('collapsed'); $('#commentDraft').focus(); }));
$('#btnCloseComments').addEventListener('click', () => $('#commentPane').classList.add('collapsed'));
$('#btnSaveComment').addEventListener('click', () => {
  const t = $('#commentDraft').value.trim();
  if (!t) return;
  comments.unshift({ text: t, author: cloudUser?.name || 'ผู้ใช้ IngUn', at: new Date().toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }) });
  localStorage.setItem('ingun_kean_comments', JSON.stringify(comments));
  $('#commentDraft').value = '';
  renderComments();
});

// ORST segmentation
async function runOrst() {
  $('#orstPane').classList.remove('collapsed');
  const text = getAllText().trim();
  if (!text) return showToast('ไม่มีข้อความให้ตัดคำ');
  if (!(await KeanEngine.available())) return showToast('ตัดคำได้ในแอป IngUn Kean หรือผ่านเว็บ IngUn Office');
  try {
    const tokens = await engine('thai_segment', { text });
    const dictCount = tokens.filter((t) => t.in_dictionary).length;
    $('#orstStats').textContent = `${tokens.length} คำ • ตรงพจนานุกรม ORST: ${dictCount}`;
    $('#orstChips').innerHTML = tokens.slice(0, 260).map((t) => t.text.trim() ? `<span class="tok ${t.in_dictionary ? 'dict' : 'other'}">${escapeHtml(t.text.trim())}</span>` : '').join('');
  } catch (e) { showToast(`ตัดคำไม่สำเร็จ: ${e}`); }
}
$('#btnRunOrst').addEventListener('click', runOrst);
$('#btnRefreshOrst').addEventListener('click', runOrst);
$('#btnToggleOrstQuick').addEventListener('click', runOrst);
$('#btnCloseOrst').addEventListener('click', () => $('#orstPane').classList.add('collapsed'));

// Design / Layout / View
$$('[data-wm]').forEach((b) => b.addEventListener('click', () => {
  watermarkText = b.dataset.wm;
  $$('.doc-watermark').forEach((w) => { w.textContent = watermarkText; w.hidden = !watermarkText; });
}));
$('#pageBgColor').addEventListener('input', (e) => $$('.doc-page').forEach((p) => (p.style.background = e.target.value)));
$('#btnPageBorder').addEventListener('click', () => $$('.doc-page').forEach((p) => p.classList.toggle('bordered')));
$('#btnMarginGov').addEventListener('click', () => applyMargins({ top_cm: 2.5, right_cm: 2.0, bottom_cm: 2.0, left_cm: 3.0 }));
$('#btnMarginNorm').addEventListener('click', () => applyMargins({ top_cm: 2.0, right_cm: 2.0, bottom_cm: 2.0, left_cm: 2.0 }));
$('#btnMarginNarrow').addEventListener('click', () => applyMargins({ top_cm: 1.2, right_cm: 1.2, bottom_cm: 1.2, left_cm: 1.2 }));
$('#btnApplyMargins').addEventListener('click', () => applyMargins({ top_cm: $('#mTop').value, right_cm: $('#mRight').value, bottom_cm: $('#mBot').value, left_cm: $('#mLeft').value }));
let landscape = false;
$('#btnOrient').addEventListener('click', () => {
  landscape = !landscape;
  pageW = landscape ? 29.7 : 21.0; pageH = landscape ? 21.0 : 29.7;
  $$('.doc-page').forEach((p) => { p.style.width = `${pageW}cm`; p.style.minHeight = `${pageH}cm`; });
  buildRulers();
});
$('#btnSizeA4').addEventListener('click', () => { pageW = 21.0; pageH = 29.7; buildRulers(); });
$('#btnSizeLetter').addEventListener('click', () => { pageW = 21.59; pageH = 27.94; buildRulers(); });
$$('[data-cols]').forEach((b) => b.addEventListener('click', () => $$('.doc-page-inner').forEach((el) => el.classList.toggle('cols-2', b.dataset.cols === '2'))));

$('#chkHRuler').addEventListener('change', (e) => $('#hRulerRow').classList.toggle('hidden', !e.target.checked));
$('#chkVRuler').addEventListener('change', (e) => $('#vRulerWrap').classList.toggle('hidden', !e.target.checked));
$('#chkGridlines').addEventListener('change', (e) => $$('.doc-page-inner').forEach((el) => el.classList.toggle('gridlines', e.target.checked)));
$('#chkParaMarks').addEventListener('change', (e) => { $$('.doc-page-inner').forEach((el) => el.classList.toggle('para-marks', e.target.checked)); $('#btnToggleParaMarks').classList.toggle('active', e.target.checked); });
$('#btnToggleParaMarks').addEventListener('click', () => { $('#chkParaMarks').checked = !$('#chkParaMarks').checked; $('#chkParaMarks').dispatchEvent(new Event('change')); });
$('#chkNavPane').addEventListener('change', (e) => $('#navPane').classList.toggle('collapsed', !e.target.checked));
$('#btnCloseNav').addEventListener('click', () => { $('#chkNavPane').checked = false; $('#navPane').classList.add('collapsed'); });

function setViewMode(mode) {
  document.body.className = mode === 'read' ? 'view-read' : mode === 'web' ? 'view-web' : '';
  $$('.sb-view-btn').forEach((b) => b.classList.remove('active'));
  $(mode === 'read' ? '#sbRead' : mode === 'web' ? '#sbWeb' : '#sbPrint').classList.add('active');
}
['#btnViewPrint', '#sbPrint'].forEach((id) => $(id).addEventListener('click', () => setViewMode('print')));
['#btnViewRead', '#sbRead'].forEach((id) => $(id).addEventListener('click', () => setViewMode('read')));
['#btnViewWeb', '#sbWeb'].forEach((id) => $(id).addEventListener('click', () => setViewMode('web')));

function setZoom(v) {
  zoomPct = Math.max(10, Math.min(500, Number(v) || 100));
  document.documentElement.style.setProperty('--zoom', String(zoomPct / 100));
  $('#zoomRange').value = String(zoomPct);
  $('#sbZoom').textContent = `${zoomPct}%`;
  syncVerticalRuler();
}
$('#zoomRange').addEventListener('input', (e) => setZoom(e.target.value));
$('#btnZoomOut').addEventListener('click', () => setZoom(zoomPct - 10));
$('#btnZoomIn').addEventListener('click', () => setZoom(zoomPct + 10));
$('#btnZoom100').addEventListener('click', () => setZoom(100));
$('#btnZoomFit').addEventListener('click', () => setZoom(85));

// Guides & Search
function showShortcutsGuide() {
  $('#guideTitle').textContent = '⌨️ คีย์ลัด Microsoft Word ใน IngUn Kean';
  $('#guideBody').innerHTML = `<div class="guide-box"><ul><li><b>Cmd/Ctrl + S:</b> บันทึก .docx</li><li><b>Cmd/Ctrl + P:</b> พิมพ์เอกสาร (เปิดหน้าต่างพิมพ์จริง)</li><li><b>Cmd/Ctrl + F:</b> ค้นหาและแทนที่</li><li><b>Cmd/Ctrl + B / I / U:</b> หนา / เอียง / ขีดเส้นใต้</li><li><b>Cmd/Ctrl + Z / Y:</b> เลิกทำ / ทำซ้ำ</li><li><b>Cmd/Ctrl + N:</b> เอกสารเปล่าใหม่</li></ul></div>`;
  $('#guideModal').hidden = false;
}
$('#btnHelpShortcuts').addEventListener('click', showShortcutsGuide);
// The font buttons open the font manager (office-tools.js).


// Tell Me command palette
const COMMANDS = [
  ['พิมพ์เอกสาร (Print)', printDocument],
  ['บันทึก .docx', () => saveDocx(false)],
  ['ส่งออก PDF', exportPdf],
  ['เปิดไฟล์ .docx/.doc', () => openFromComputer()],
  ['ตัดคำไทย ORST', runOrst],
  ['ค้นหาและแทนที่', () => ($('#findModal').hidden = false)],
  ['เพิ่มหน้าใหม่', addPage],
  ['สร้างสารบัญอัตโนมัติ', () => $('#btnInsertToc').click()],
  ['ผสานจดหมาย CSV', () => $('#csvMergeInput').click()],
  ['เพิ่มข้อคิดเห็น', () => $('#btnAddCommentReview').click()],
  ['แสดง/ซ่อนไม้บรรทัดแนวตั้ง', () => { $('#chkVRuler').checked = !$('#chkVRuler').checked; $('#chkVRuler').dispatchEvent(new Event('change')); }],
  ['นำเข้าแบบอักษร', () => $('#fontImportInput').click()],
  ['แบบอักษรในเอกสาร', () => KeanOfficeTools.openFontManager()],
  ['ระยะห่างตัวอักษร (บีบ/ขยาย)', () => $('#btnCharSpacing').click()],
  ['ย่อหน้าราชการ', () => KeanOfficeTools.applyGovParagraph()],
  ['กลับหน้าแรก (Home)', goHome],
];
$('#tellMeInput').addEventListener('input', (e) => {
  const q = e.target.value.trim().toLowerCase();
  const menu = $('#tellMeMenu');
  if (!q) { menu.hidden = true; return; }
  const hits = COMMANDS.filter(([lbl]) => lbl.toLowerCase().includes(q));
  menu.innerHTML = hits.map(([lbl], i) => `<div class="tm-item" data-tm="${escapeHtml(lbl)}">${escapeHtml(lbl)}</div>`).join('') || '<div class="tm-item">ไม่พบคำสั่ง</div>';
  menu.hidden = false;
  menu.querySelectorAll('[data-tm]').forEach((it) => it.addEventListener('click', () => {
    const found = COMMANDS.find(([l]) => l === it.dataset.tm);
    if (found) found[1]();
    menu.hidden = true;
    $('#tellMeInput').value = '';
  }));
});

// Digits, Find/Replace, ReadOnly
const thD = ['๐','๑','๒','๓','๔','๕','๖','๗','๘','๙'];
$('#btnToThaiDigits').addEventListener('click', () => $$('.doc-page-inner').forEach((el) => (el.innerHTML = el.innerHTML.replace(/>([^<]+)</g, (_, t) => '>' + t.replace(/[0-9]/g, (d) => thD[d]) + '<'))));
$('#btnToArabicDigits').addEventListener('click', () => $$('.doc-page-inner').forEach((el) => (el.innerHTML = el.innerHTML.replace(/>([^<]+)</g, (_, t) => '>' + t.replace(/[๐-๙]/g, (d) => thD.indexOf(d)) + '<'))));
['#btnFindReplace', '#btnFindReplace2'].forEach((id) => $(id).addEventListener('click', () => ($('#findModal').hidden = false)));
$('#btnDoReplaceAll').addEventListener('click', () => {
  const f = $('#findText').value, r = $('#replaceText').value;
  if (f) $$('.doc-page-inner').forEach((el) => (el.innerHTML = el.innerHTML.split(f).join(escapeHtml(r))));
  $('#findModal').hidden = true;
  showToast(`แทนที่ “${f}” แล้ว`);
});
// Select all, as in Word: every page's text, never the menus and toolbars around them.
// In a text box that is being typed in, only that box's text. Each page is a box of its
// own, and a selection cannot cross from one box to the next, so while everything is
// selected the pages are joined into one for the moment (the page numbers and
// watermarks stay out of it); the first click, arrow or typed letter lets go again.
let selectAllJoined = false;
function leaveSelectAll() {
  if (!selectAllJoined) return;
  selectAllJoined = false;
  const pc = $('#pagesContainer');
  pc.removeAttribute('contenteditable');
  pc.querySelectorAll('.doc-page-num, .doc-watermark').forEach((n) => n.removeAttribute('contenteditable'));
}
function selectAllDocument() {
  const inners = $$('#pagesContainer .doc-page-inner');
  if (!inners.length) return;
  const last = inners[inners.length - 1];
  if (inners.length > 1) {
    const pc = $('#pagesContainer');
    pc.querySelectorAll('.doc-page-num, .doc-watermark').forEach((n) => n.setAttribute('contenteditable', 'false'));
    pc.setAttribute('contenteditable', 'true');
    selectAllJoined = true;
    pc.focus({ preventScroll: true });
  } else if (document.activeElement !== inners[0]) {
    inners[0].focus({ preventScroll: true });
  }
  const r = document.createRange();
  r.setStart(inners[0], 0);
  r.setEnd(last, last.childNodes.length);
  const sel = window.getSelection();
  sel.removeAllRanges();
  sel.addRange(r);
}
document.addEventListener('selectionchange', () => {
  if (selectAllJoined && window.getSelection().isCollapsed) leaveSelectAll();
});
document.addEventListener('pointerdown', leaveSelectAll, true);
document.addEventListener('keydown', (e) => {
  if (!selectAllJoined) return;
  if (['Shift', 'Control', 'Meta', 'Alt', 'CapsLock'].includes(e.key)) return;
  if ((e.ctrlKey || e.metaKey) && !['KeyX', 'KeyV'].includes(e.code)) return; // copy, bold, font size...
  if (e.key === 'Delete' || e.key === 'Backspace' || (e.ctrlKey || e.metaKey) && e.code === 'KeyX') {
    // Everything goes, as in Word: one empty page is left.
    if ((e.ctrlKey || e.metaKey) && e.code === 'KeyX') document.execCommand('copy');
    e.preventDefault();
    leaveSelectAll();
    const pages = $$('#pagesContainer .doc-page');
    pages.slice(1).forEach((p) => p.remove());
    const inner = pages[0].querySelector('.doc-page-inner');
    inner.innerHTML = '<p><br></p>';
    inner.focus();
    const r = document.createRange();
    r.setStart(inner.firstChild, 0);
    r.collapse(true);
    window.getSelection().removeAllRanges();
    window.getSelection().addRange(r);
    inner.dispatchEvent(new Event('input', { bubbles: true }));
    return;
  }
  // Anything else starts from the beginning of the document.
  leaveSelectAll();
  const first = $('#pagesContainer .doc-page-inner');
  if (e.key.length === 1 || e.key === 'Enter' || (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    first.focus();
    const r = document.createRange();
    r.setStart(first, 0);
    r.collapse(true);
    window.getSelection().removeAllRanges();
    window.getSelection().addRange(r);
  }
}, true);
$('#btnSelectAll').addEventListener('click', selectAllDocument);
$('#btnWordCountDlg').addEventListener('click', () => {
  const t = getAllText().trim();
  showToast(`หน้า: ${$$('.doc-page').length} • คำ: ${t ? t.split(/\s+/).length : 0} • อักขระ: ${t.replace(/\s/g,'').length}`);
});
let ro = false;
$('#btnReadOnlyToggle').addEventListener('click', () => { ro = !ro; $$('.doc-page-inner').forEach((el) => el.setAttribute('contenteditable', String(!ro))); showToast(ro ? 'ล็อกอ่านอย่างเดียวแล้ว' : 'ปลดล็อกแก้ไขได้แล้ว'); });

// Cloud Account (trusted IngUn API only)
let cloudToken = localStorage.getItem('ingun_cloud_token') || '';
let cloudUser = JSON.parse(localStorage.getItem('ingun_cloud_user') || 'null');
function refreshAccountUi() {
  if (cloudUser && cloudToken) {
    $('#accountLabel').textContent = cloudUser.name;
    $('#startSignInBtn').textContent = cloudUser.name;
    $('#sbCloud').textContent = `☁️ ${cloudUser.name}`;
    $('#authPanel').hidden = true;
    $('#cloudFilesPanel').hidden = false;
    $('#signedInInfo').textContent = `ลงชื่อเข้าใช้: ${cloudUser.name} (${cloudUser.email})`;
  } else {
    $('#accountLabel').textContent = 'ลงชื่อเข้าใช้';
    $('#startSignInBtn').textContent = 'ลงชื่อเข้าใช้';
    $('#sbCloud').textContent = 'ออฟไลน์';
    $('#authPanel').hidden = false;
    $('#cloudFilesPanel').hidden = true;
  }
}
function safeBase() {
  const raw = $('#cloudServerUrl').value.trim().replace(/\/$/, '');
  if (raw.startsWith('https://ingun-office.vercel.app') || raw.startsWith('http://127.0.0.1:') || raw.startsWith('http://localhost:')) return raw;
  showToast('อนุญาตเฉพาะเซิร์ฟเวอร์ IngUn หรือ Localhost'); return null;
}
async function doAuth(ep) {
  const b = safeBase(); if (!b) return;
  try {
    const r = await fetch(`${b}/api/auth/${ep}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: $('#authEmail').value.trim(), password: $('#authPass').value, name: $('#authName').value.trim() }) });
    const d = await r.json(); if (!r.ok) throw new Error(d.error);
    cloudToken = d.token; cloudUser = d.user;
    localStorage.setItem('ingun_cloud_token', cloudToken);
    localStorage.setItem('ingun_cloud_user', JSON.stringify(cloudUser));
    refreshAccountUi(); showToast('เชื่อมต่อ IngUn Account สำเร็จ');
  } catch (e) { showToast(`Cloud: ${e.message}`); }
}
async function uploadCloud() {
  const b = safeBase();
  if (!b || !cloudToken) { $('#accountModal').hidden = false; return; }
  const r = await fetch(`${b}/api/cloud/files`, { method: 'POST', headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${cloudToken}` }, body: JSON.stringify({ app: 'kean', title: $('#docTitle').value, content_html: $('#pagesContainer').innerHTML }) });
  showToast(r.ok ? 'บันทึกขึ้น IngUn Cloud สำเร็จ' : 'บันทึกขึ้น Cloud ไม่สำเร็จ');
}
async function loadCloud() {
  const b = safeBase(); if (!b || !cloudToken) return;
  const r = await fetch(`${b}/api/cloud/files`, { headers: { Authorization: `Bearer ${cloudToken}` } });
  const d = await r.json();
  $('#cloudFileList').innerHTML = (d.files || []).map((f) => `<div class="cf-item"><span>📄 ${escapeHtml(f.title)}</span><button class="btn sm primary" data-co="${f.id}">เปิด</button></div>`).join('') || '<small>ยังไม่มีไฟล์</small>';
  $$('[data-co]').forEach((btn) => btn.addEventListener('click', async () => {
    const rr = await fetch(`${b}/api/cloud/files/${btn.dataset.co}`, { headers: { Authorization: `Bearer ${cloudToken}` } });
    const dd = await rr.json();
    if (dd.content_html) { openEditor(dd.title, dd.content_html); $('#accountModal').hidden = true; }
  }));
}
$('#btnAccount').addEventListener('click', () => { $('#accountModal').hidden = false; refreshAccountUi(); if (cloudToken) loadCloud(); });
$('#btnFileCloudOpen').addEventListener('click', () => { $('#accountModal').hidden = false; if (cloudToken) loadCloud(); });
['#btnFileCloudSave', '#btnShareCloud', '#btnUploadCloud'].forEach((id) => $(id).addEventListener('click', uploadCloud));
$('#btnRefreshCloud').addEventListener('click', loadCloud);
$('#btnLogin').addEventListener('click', () => doAuth('login'));
$('#btnRegister').addEventListener('click', () => doAuth('register'));
$('#btnLogout').addEventListener('click', () => { cloudToken = ''; cloudUser = null; localStorage.removeItem('ingun_cloud_token'); localStorage.removeItem('ingun_cloud_user'); refreshAccountUi(); });
$('#btnOpenBrowserMode').addEventListener('click', () => window.open('https://ingun-office.vercel.app/kean.html', '_blank', 'noopener,noreferrer'));

// Wire core buttons & shortcuts
['#btnOpenFile', '#btnFileOpen'].forEach((id) => $(id).addEventListener('click', () => openFromComputer()));
$('#fileInput').addEventListener('change', (e) => { handleOpenFile(e.target.files?.[0]); e.target.value = ''; });
['#btnQuickSave', '#btnFileSave'].forEach((id) => $(id).addEventListener('click', () => saveDocx(false)));
$('#btnFileSaveDisk').addEventListener('click', () => saveDocx(true));
$('#btnExportPdf').addEventListener('click', exportPdf);
$('#btnFilePdf').addEventListener('click', exportPdf);
['#btnPrint', '#btnFilePrint'].forEach((id) => $(id).addEventListener('click', printDocument));
$('#btnFileNew').addEventListener('click', () => { openEditor('Document1', TEMPLATES.blank.html, TEMPLATES.blank.margins); });
$('#btnUndo').addEventListener('click', () => KeanHistory.undo());
$('#btnRedo').addEventListener('click', () => KeanHistory.redo());
$('#btnCopy').addEventListener('click', () => document.execCommand('copy'));
$('#btnCut').addEventListener('click', () => document.execCommand('cut'));
$('#btnPaste').addEventListener('click', async () => { try { document.execCommand('insertText', false, await navigator.clipboard.readText()); } catch { showToast('ใช้ Cmd+V / Ctrl+V เพื่อวาง'); } });
$$('[data-close]').forEach((b) => b.addEventListener('click', () => ($('#' + b.dataset.close).hidden = true)));

// Every change of the document is recorded for Undo once it settles.
new MutationObserver(() => KeanHistory.schedule(500)).observe($('#pagesContainer'), { childList: true, subtree: true, characterData: true, attributes: true });
// Undo from the system's Edit menu (macOS) goes to the same history.
$('#pagesContainer').addEventListener('beforeinput', (e) => {
  if (e.inputType === 'historyUndo') { e.preventDefault(); KeanHistory.undo(); }
  else if (e.inputType === 'historyRedo') { e.preventDefault(); KeanHistory.redo(); }
});

// Closing the window with unsaved changes asks first.
IngUnApp.guardClose({
  isDirty: () => KeanHistory.isDirty(),
  save: () => saveDocx(false),
  name: () => $('#docTitle').value.trim() || 'Document1',
});

// AutoSave on edit
$('#pagesContainer').addEventListener('input', () => {
  $('#saveStatus').textContent = 'กำลังแก้ไข...';
  updateStats();
  if ($('#chkAutoSave').checked) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = setTimeout(() => {
      saveRecent($('#docTitle').value.trim() || 'Document1', $('#pagesContainer').innerHTML, 'บันทึกอัตโนมัติ');
      $('#saveStatus').textContent = 'บันทึกแล้ว';
    }, 1200);
  }
});

// ================================================================
// Rich Microsoft Office ScreenTips (instant hover menu descriptions!)
// ================================================================
const EXTRA_TIPS = {
  btnFileHome: ['หน้าแรก', '', 'กลับไปยังหน้าจอเริ่มต้นและรายการเอกสารล่าสุด'],
  btnFileNew: ['เอกสารเปล่าใหม่', '⌘N / Ctrl+N', 'สร้างกระดาษ A4 เปล่าแผ่นใหม่'],
  btnFileOpen: ['เปิดไฟล์จากเครื่อง', '⌘O / Ctrl+O', 'เปิดไฟล์ .docx, .doc, .docm, .dotx หรือ .txt'],
  btnOpenFile: ['เปิดไฟล์เอกสาร', '⌘O / Ctrl+O', 'เลือกไฟล์ Word (.docx / .doc) จากในเครื่อง'],
  btnFileSave: ['บันทึกเป็น .docx', '⌘S / Ctrl+S', 'บันทึกเอกสารในรูปแบบมาตรฐาน Microsoft Word (.docx)'],
  btnFileSaveDisk: ['บันทึกลงโฟลเดอร์ Downloads', '', 'บันทึกไฟล์ .docx ลงโฟลเดอร์ Downloads ทันที'],
  btnFilePrint: ['พิมพ์เอกสาร', '⌘P / Ctrl+P', 'สร้าง PDF และเปิดหน้าต่างสั่งพิมพ์ของระบบ'],
  btnFilePdf: ['ส่งออกเป็น PDF', '⌘⇧S / Ctrl+Shift+S', 'แปลงเอกสารเป็นไฟล์ PDF พร้อมใช้งาน'],
  btnExportPdf: ['ส่งออกเป็น PDF', '⌘⇧S / Ctrl+Shift+S', 'บันทึกเอกสารปัจจุบันออกเป็นไฟล์ PDF'],
  btnPaste: ['วางข้อความ', '⌘V / Ctrl+V', 'วางเนื้อหาจากคลิปบอร์ดลงในตำแหน่งเคอร์เซอร์'],
  btnCut: ['ตัดข้อความ', '⌘X / Ctrl+X', 'ตัดข้อความที่เลือกเก็บไว้ในคลิปบอร์ด'],
  btnCopy: ['คัดลอกข้อความ', '⌘C / Ctrl+C', 'คัดลอกข้อความที่เลือกไปยังคลิปบอร์ด'],
  btnFmtPainter: ['ตัวคัดลอกรูปแบบ', '', 'คัดลอกฟอนต์ สี และขนาดจากข้อความต้นแบบไประบายใส่ข้อความอื่น'],
  btnFindReplace: ['ค้นหาและแทนที่', '⌘F / Ctrl+F', 'ค้นหาคำในเอกสารและแทนที่อัตโนมัติ'],
  btnSelectAll: ['เลือกทั้งหมด', '⌘A / Ctrl+A', 'คลุมเลือกเนื้อหาทั้งหมดในหน้ากระดาษ'],
  btnToggleOrstQuick: ['ตัดคำภาษาไทย ORST', '', 'เปิดแถบวิเคราะห์การตัดคำตามพจนานุกรมราชบัณฑิตยสถาน'],
  btnTablePicker: ['แทรกตาราง', '', 'คลิกเพื่อเลือกจำนวนคอลัมน์และแถวของตาราง'],
  btnInsertImage: ['แทรกรูปภาพ', '', 'เลือกรูปภาพจากเครื่องเพื่อแทรกลงในเอกสาร'],
  btnInsertPage: ['เพิ่มหน้ากระดาษ A4', '', 'เพิ่มแผ่นกระดาษ A4 หน้าถัดไปพร้อมเลขหน้า'],
  btnInsertPageBreak: ['แทรกตัวแบ่งหน้า', '', 'ขึ้นหน้ากระดาษ A4 แผ่นใหม่ทันที'],
  btnInsertPageNum: ['แทรกเลขหน้าแบบราชการ', '', 'แทรกเลขหน้ารูปแบบ - 2 - กึ่งกลางตามระเบียบงานสารบรรณ'],
  btnInsertTextbox: ['แทรกกล่องข้อความ', '', 'กล่องข้อความแบบ Word วางได้อิสระ คลิกกล่องเพื่อย้าย ปรับขนาด เปิดปิดเส้นขอบ หรือลบ'],
  btnInsertGarudaSlot: ['แทรกช่องวางตราครุฑ', '', 'วางกรอบกำหนดตำแหน่งตราครุฑมาตรฐาน 3 ซม. / 1.5 ซม.'],
  btnInsertLink: ['แทรกลิงก์เชื่อมโยง', '⌘K / Ctrl+K', 'ผูก URL เว็บไซต์เข้ากับข้อความที่เลือก'],
  btnInsertComment: ['แทรกข้อคิดเห็น', '', 'เปิดแผงบันทึกข้อคิดเห็นประกอบการตรวจเอกสาร'],
  btnInsertHeader: ['ตั้งค่าหัวกระดาษ', '', 'เพิ่มข้อความส่วนหัวด้านบนของทุกหน้า'],
  btnInsertFooter: ['ตั้งค่าท้ายกระดาษ', '', 'เพิ่มข้อความส่วนท้ายด้านล่างของทุกหน้า'],
  btnInsertDotLine: ['แทรกเส้นประกรอกข้อมูล', '', 'แทรกเส้นประสำหรับเว้นช่องว่างให้กรอกข้อมูล'],
  btnInsertCheckbox: ['แทรกช่องทำเครื่องหมายว่าง ☐', '', 'แทรกสัญลักษณ์กล่องตัวเลือกแบบยังไม่ติ๊ก'],
  btnInsertChecked: ['แทรกช่องทำเครื่องหมาย ☑', '', 'แทรกสัญลักษณ์กล่องตัวเลือกแบบติ๊กถูกแล้ว'],
  btnInsertDate: ['แทรกวันที่ไทย', '', 'แทรกวันที่ปัจจุบันรูปแบบภาษาไทย (พ.ศ.)'],
  btnInsertHR: ['แทรกเส้นคั่นแนวนอน', '', 'แทรกเส้นตรงคั่นแบ่งส่วนเนื้อหา'],
  btnMarginGov: ['ระยะขอบตามระเบียบงานสารบรรณ', '', 'ซ้าย 3.0 ซม. • ขวา 2.0 ซม. • บน 2.5 ซม. • ล่าง 2.0 ซม.'],
  btnMarginNorm: ['ระยะขอบปกติ (2.0 ซม.)', '', 'ตั้งระยะขอบทุกด้านเท่ากันที่ 2.0 ซม.'],
  btnMarginNarrow: ['ระยะขอบแคบ (1.2 ซม.)', '', 'เพิ่มพื้นที่พิมพ์สูงสุด ขอบทุกด้าน 1.2 ซม.'],
  btnOrient: ['สลับแนวตั้ง / แนวนอน', '', 'หมุนหน้ากระดาษ A4 ระหว่างแนวตั้ง (Portrait) และแนวนอน (Landscape)'],
  btnZoomOut: ['ย่อขนาดหน้ากระดาษ', '⌘- / Ctrl+-', 'ลดเปอร์เซ็นต์การแสดงผลกระดาษ (ซิงก์กับไม้บรรทัด)'],
  btnZoomIn: ['ขยายขนาดหน้ากระดาษ', '⌘+ / Ctrl++', 'เพิ่มเปอร์เซ็นต์การแสดงผลกระดาษ (ซิงก์กับไม้บรรทัด)'],
  btnZoom100: ['ขนาดจริง 100%', '⌘0 / Ctrl+0', 'รีเซ็ตการย่อ/ขยายกลับมาที่ 100%'],
  btnZoomFit: ['พอดีความกว้างหน้าจอ', '', 'ปรับย่อกระดาษให้มองเห็นเต็มแผ่นสะดวกขึ้น'],
};

function initScreenTips() {
  for (const [id, [name, kbd, desc]] of Object.entries(EXTRA_TIPS)) {
    const el = document.getElementById(id);
    if (el) el.dataset.tip = `${name}${kbd ? ` (${kbd})` : ''} — ${desc}`;
  }
  $$('[title]').forEach((el) => {
    if (!el.dataset.tip) el.dataset.tip = el.getAttribute('title');
    el.removeAttribute('title');
  });
  $$('.rbtn-big, .rbtn-sm, .rtab, .style-card').forEach((el) => {
    if (!el.dataset.tip) {
      const txt = el.innerText.replace(/\s+/g, ' ').trim();
      if (txt) el.dataset.tip = `${txt} — คลิกเพื่อใช้งานคำสั่งนี้`;
    }
  });

  const tipEl = $('#officeTooltip');
  let tipTimer = null;

  document.addEventListener('mouseover', (e) => {
    const target = e.target.closest?.('[data-tip], [title]');
    if (!target) return;
    if (target.hasAttribute('title') && !target.dataset.tip) {
      target.dataset.tip = target.getAttribute('title');
      target.removeAttribute('title');
    }
    const raw = target.dataset.tip;
    if (!raw) return;
    clearTimeout(tipTimer);
    tipTimer = setTimeout(() => {
      const [headPart, ...rest] = raw.split('—');
      const desc = rest.join('—').trim();
      const kbdMatch = headPart.match(/\(([^)]*(?:Cmd|Ctrl|⌘)[^)]*)\)/i);
      const titleClean = headPart.replace(/\(([^)]*(?:Cmd|Ctrl|⌘)[^)]*)\)/i, '').trim();
      tipEl.innerHTML = `<div class="ot-head"><span>${escapeHtml(titleClean)}</span>${kbdMatch ? `<span class="ot-kbd">${escapeHtml(kbdMatch[1])}</span>` : ''}</div>${desc ? `<div class="ot-desc">${escapeHtml(desc)}</div>` : ''}`;
      tipEl.hidden = false;
      const r = target.getBoundingClientRect();
      const left = Math.max(8, Math.min(window.innerWidth - 290, r.left));
      const top = r.bottom + 8 + 70 > window.innerHeight ? Math.max(8, r.top - 58) : r.bottom + 6;
      tipEl.style.left = `${left}px`;
      tipEl.style.top = `${top}px`;
    }, 140);
  });

  document.addEventListener('mouseout', (e) => {
    if (e.target.closest?.('[data-tip]')) {
      clearTimeout(tipTimer);
      tipEl.hidden = true;
    }
  });
  document.addEventListener('mousedown', () => { clearTimeout(tipTimer); tipEl.hidden = true; });
}

function showShortcutsGuide() {
  $('#guideTitle').textContent = '⌨️ คีย์ลัดทั้งหมดใน IngUn Kean (รองรับทั้ง Ctrl และ Command ⌘)';
  $('#guideBody').innerHTML = `<div class="guide-box"><ul>
    <li><b>⌘/Ctrl + S:</b> บันทึกไฟล์ .docx • <b>⌘/Ctrl + Shift + S:</b> ส่งออก PDF</li>
    <li><b>⌘/Ctrl + O:</b> เปิดไฟล์จากเครื่อง • <b>⌘/Ctrl + N:</b> สร้างเอกสารเปล่าใหม่</li>
    <li><b>⌘/Ctrl + P:</b> พิมพ์เอกสาร (เปิดหน้าต่างพิมพ์จริง)</li>
    <li><b>⌘/Ctrl + + (=) / ⌘/Ctrl + - / ⌘/Ctrl + 0:</b> ขยาย / ย่อ / รีเซ็ตขนาดกระดาษ 100% (หรือ ⌘/Ctrl + หมุนลูกกลิ้งเมาส์)</li>
    <li><b>⌘/Ctrl + B / I / U:</b> ตัวหนา / ตัวเอียง / ขีดเส้นใต้</li>
    <li><b>⌘/Ctrl + L / E / R / J:</b> ชิดซ้าย / กึ่งกลาง / ชิดขวา / จัดกระจายแบบไทย</li>
    <li><b>⌘/Ctrl + ] / [:</b> เพิ่ม / ลดขนาดตัวอักษรทีละ 1 pt</li>
    <li><b>⌘/Ctrl + F / H:</b> ค้นหาและแทนที่ • <b>⌘/Ctrl + Z / Y:</b> เลิกทำ / ทำซ้ำ</li>
  </ul></div>`;
  $('#guideModal').hidden = false;
}

// Complete Keyboard Shortcuts (macOS Command ⌘ + Windows/Linux Ctrl)
// Shortcuts are matched by the physical key (event.code), so they work with the Thai
// keyboard layout and with Cmd on a Mac as well as Ctrl on Windows and Linux.
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    $$('.modal').forEach((m) => (m.hidden = true));
    $('#tblPickerPop').hidden = true;
    $('#tellMeMenu').hidden = true;
    return;
  }
  const K = (key, o) => IngUnApp.is(e, key, o);
  if (e.code === 'F12' && !$('#editorShell').hidden) { e.preventDefault(); saveDocx(true); return; }
  if (!(e.metaKey || e.ctrlKey)) return;
  if (K('O')) { e.preventDefault(); openFromComputer(); return; }
  if (K('N')) { e.preventDefault(); openEditor('Document1', TEMPLATES.blank.html, TEMPLATES.blank.margins); return; }
  const inField = ['INPUT', 'SELECT', 'TEXTAREA'].includes(document.activeElement?.tagName);
  if (K('A')) {
    if (inField) return; // the box's own text
    const host = document.activeElement;
    if (host?.isContentEditable && !host.classList.contains('doc-page-inner') && host.closest('#pagesContainer')) return; // a text box
    e.preventDefault();
    if (!$('#editorShell').hidden) selectAllDocument();
    return;
  }
  if ($('#editorShell').hidden) return;

  if (K('S', { shift: true })) { e.preventDefault(); exportPdf(); }
  else if (K('S')) { e.preventDefault(); saveDocx(false); }
  else if (K('P')) { e.preventDefault(); printDocument(); }
  else if (!inField && (K('Z', { shift: true }) || K('Y'))) { e.preventDefault(); KeanHistory.redo(); }
  else if (!inField && K('Z')) { e.preventDefault(); KeanHistory.undo(); }
  else if (K('F') || K('H')) { e.preventDefault(); $('#findModal').hidden = false; $('#findText').focus(); }
  else if (K('Equal') || K('Equal', { shift: true }) || e.code === 'NumpadAdd') { e.preventDefault(); setZoom(zoomPct + 10); }
  else if (K('Minus') || e.code === 'NumpadSubtract') { e.preventDefault(); setZoom(zoomPct - 10); }
  else if (K('0') || e.code === 'Numpad0') { e.preventDefault(); setZoom(100); }
  else if (K('BracketRight')) { e.preventDefault(); applyExactSize((parseFloat($('#fontSize').value) || 16) + 1); }
  else if (K('BracketLeft')) { e.preventDefault(); applyExactSize((parseFloat($('#fontSize').value) || 16) - 1); }
  else if (inField) return;
  else if (K('B')) { e.preventDefault(); document.execCommand('bold'); syncRibbonFromCursor(); }
  else if (K('I')) { e.preventDefault(); document.execCommand('italic'); syncRibbonFromCursor(); }
  else if (K('U')) { e.preventDefault(); document.execCommand('underline'); syncRibbonFromCursor(); }
  else if (K('L')) { e.preventDefault(); applyAlignment('left'); }
  else if (K('E')) { e.preventDefault(); applyAlignment('center'); }
  else if (K('R')) { e.preventDefault(); applyAlignment('right'); }
  else if (K('J')) { e.preventDefault(); applyAlignment('thai'); }
  else if (K('K')) { e.preventDefault(); $('#btnInsertLink').click(); }
});

// Ctrl / Cmd + Mouse Wheel smooth zoom
window.addEventListener('wheel', (e) => {
  if ((e.metaKey || e.ctrlKey) && !$('#editorShell').hidden) {
    e.preventDefault();
    setZoom(zoomPct + (e.deltaY < 0 ? 10 : -10));
  }
}, { passive: false });

// New paragraphs are <p> (not <div>) in every webview, like Word paragraphs.
document.execCommand('defaultParagraphSeparator', false, 'p');
ThaiLayout.install();
// Pasting from this document or from the web: keep formatting, drop our internal markers
// and anything that could run code.
$('#pagesContainer').addEventListener('paste', (e) => {
  const html = e.clipboardData?.getData('text/html');
  if (!html) return;
  e.preventDefault();
  document.execCommand('insertHTML', false, KeanDoc.cleanPastedHtml(html));
});

// Initialize on Start / Home Screen (NO forced sample file!)
setGreeting();
renderRecents();
refreshAccountUi();
if (IngUnApp.desktop) {
  // On a computer this is Save As: choose a new place or name.
  $('#btnFileSaveDisk').innerHTML = '<span>💾</span><small>บันทึก<br/>เป็น…</small>';
  EXTRA_TIPS.btnFileSaveDisk = ['บันทึกเป็น', 'F12', 'บันทึกเอกสารเป็นไฟล์ใหม่ เลือกชื่อและที่เก็บเอง'];
}
initScreenTips();
