const invoke = window.__TAURI__?.core?.invoke;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

let toastTimer;
function showToast(msg) {
  const el = $('#toast');
  el.textContent = msg;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.hidden = true), 2800);
}

function escapeHtml(s) {
  return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function b64FromBytes(bytes) {
  let bin = '';
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin);
}

function downloadBase64(b64, filename, mime) {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  const url = URL.createObjectURL(new Blob([bytes], { type: mime }));
  const a = document.createElement('a');
  a.href = url; a.download = filename; a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function uid() { return 'e' + Math.random().toString(36).slice(2, 8); }

const TEMPLATES = {
  blank: () => ({
    title: 'Presentation1', author: 'IngUn Kui User', source_format: 'pptx',
    slides: [{
      id: uid(), title: 'สไลด์ 1', background: '#ffffff', notes: '',
      elements: [
        { id: uid(), kind: 'text', x: 10, y: 26, width: 80, height: 20, text: 'คลิกสองครั้งเพื่อเพิ่มชื่อเรื่อง', bg_color: 'transparent', text_color: '#201f1e', font_size: 40, bold: true, align: 'center', border_radius: 0, line_height: 1.25, font_family: 'Sarabun' },
        { id: uid(), kind: 'text', x: 18, y: 50, width: 64, height: 14, text: 'คลิกสองครั้งเพื่อเพิ่มคำบรรยายรอง', bg_color: 'transparent', text_color: '#605e5c', font_size: 22, bold: false, align: 'center', border_radius: 0, line_height: 1.25, font_family: 'Sarabun' },
      ],
    }],
  }),
  pitch: () => ({
    title: 'งานนำเสนอโครงการ', author: 'IngUn Kui User', source_format: 'pptx',
    slides: [{
      id: uid(), title: 'สไลด์ปก', background: '#fff7ed', notes: 'เปิดการนำเสนอ',
      elements: [
        { id: uid(), kind: 'badge', x: 6, y: 12, width: 30, height: 10, text: '✨ IngUn Kui • Canva Studio', bg_color: '#d24726', text_color: '#ffffff', font_size: 16, bold: true, align: 'center', border_radius: 999, line_height: 1.2, font_family: 'Sarabun' },
        { id: uid(), kind: 'text', x: 6, y: 28, width: 88, height: 24, text: 'ออกแบบสไลด์ภาษาไทย\nสวย คมชัด ใช้งานง่าย', bg_color: 'transparent', text_color: '#7c2d12', font_size: 40, bold: true, align: 'left', border_radius: 0, line_height: 1.25, font_family: 'Sarabun' },
        { id: uid(), kind: 'text', x: 6, y: 60, width: 78, height: 18, text: 'ลากจัดวาง ย่อ/ขยายมุมกล่อง และแก้ไขไฟล์ PDF ได้ในตัวเดียว', bg_color: 'transparent', text_color: '#9a3412', font_size: 20, bold: false, align: 'left', border_radius: 0, line_height: 1.3, font_family: 'Sarabun' },
      ],
    }],
  }),
  gov: () => ({
    title: 'บรรยายสรุปหน่วยงาน', author: 'IngUn Kui User', source_format: 'pptx',
    slides: [{
      id: uid(), title: 'สรุปผลการดำเนินงาน', background: '#eff6ff', notes: '',
      elements: [
        { id: uid(), kind: 'text', x: 8, y: 12, width: 84, height: 16, text: 'รายงานสรุปผลการดำเนินงานประจำปี ๒๕๖๙', bg_color: 'transparent', text_color: '#1e3a8a', font_size: 34, bold: true, align: 'center', border_radius: 0, line_height: 1.25, font_family: 'TH SarabunPSK' },
        { id: uid(), kind: 'shape', x: 8, y: 34, width: 40, height: 46, text: 'เป้าหมายหลัก\n• ความถูกต้องตามระเบียบ\n• ความรวดเร็วในการบริการ', bg_color: '#ffffff', text_color: '#0f172a', font_size: 22, bold: false, align: 'left', border_radius: 12, line_height: 1.35, font_family: 'TH SarabunPSK' },
        { id: uid(), kind: 'shape', x: 52, y: 34, width: 40, height: 46, text: 'ผลสัมฤทธิ์\n• ลดเวลาจัดทำเอกสาร 60%\n• รองรับฟอนต์ราชการครบ', bg_color: '#dbeafe', text_color: '#1e3a8a', font_size: 22, bold: true, align: 'left', border_radius: 12, line_height: 1.35, font_family: 'TH SarabunPSK' },
      ],
    }],
  }),
};

let deck = TEMPLATES.blank();
let activeSlideIdx = 0;
let selectedElId = null;
// Ctrl+A (Cmd+A on a Mac) selects every box on the slide, as in PowerPoint: formatting,
// the arrow keys and Delete then apply to all of them. A click selects one box again.
let allEls = false;
let pdfInspectState = null;
let zoomPct = 100;
let undoStack = [];
let redoStack = [];
let recents = JSON.parse(localStorage.getItem('ingun_kui_recents') || '[]');
let activeRecTab = 'recent';

function pushUndo() {
  undoStack.push(JSON.stringify(deck));
  if (undoStack.length > 30) undoStack.shift();
  redoStack = [];
}

function undo() {
  if (!undoStack.length) return showToast('ไม่มีรายการให้เลิกทำ');
  redoStack.push(JSON.stringify(deck));
  deck = JSON.parse(undoStack.pop());
  activeSlideIdx = Math.min(activeSlideIdx, deck.slides.length - 1);
  render();
  showToast('เลิกทำแล้ว');
}

function redo() {
  if (!redoStack.length) return showToast('ไม่มีรายการให้ทำซ้ำ');
  undoStack.push(JSON.stringify(deck));
  deck = JSON.parse(redoStack.pop());
  activeSlideIdx = Math.min(activeSlideIdx, deck.slides.length - 1);
  render();
  showToast('ทำซ้ำแล้ว');
}

function saveRecent(d) {
  const entry = {
    id: recents.find((r) => r.title === d.title)?.id || 'dk_' + Date.now(),
    title: d.title,
    pinned: recents.find((r) => r.title === d.title)?.pinned || false,
    updatedAt: new Date().toISOString(),
    data: JSON.stringify(d).length < 1_800_000 ? d : null,
  };
  recents = [entry, ...recents.filter((r) => r.title !== d.title)].slice(0, 16);
  try { localStorage.setItem('ingun_kui_recents', JSON.stringify(recents)); } catch {}
  renderRecents();
}

function renderRecents() {
  const list = activeRecTab === 'pinned' ? recents.filter((r) => r.pinned) : recents;
  $('#recentList').innerHTML = list.length
    ? list.map((r) => `<div class="rec-row" data-id="${r.id}"><div class="rec-left"><div class="rec-ico">P</div><div class="rec-info"><b>${escapeHtml(r.title)}</b><small>${new Date(r.updatedAt).toLocaleString('th-TH')}</small></div></div><button class="pane-close" data-pin="${r.id}">${r.pinned ? '📌' : '📍'}</button></div>`).join('')
    : `<div class="empty-rec">ยังไม่มีงานนำเสนอล่าสุด — กด “งานนำเสนอเปล่า” หรือ “เปิดจากเครื่อง” เพื่อเริ่มต้น</div>`;
  $$('[data-pin]').forEach((b) => b.addEventListener('click', (e) => {
    e.stopPropagation();
    const it = recents.find((r) => r.id === b.dataset.pin);
    if (it) { it.pinned = !it.pinned; localStorage.setItem('ingun_kui_recents', JSON.stringify(recents)); renderRecents(); }
  }));
  $$('.rec-row').forEach((row) => row.addEventListener('click', () => {
    const it = recents.find((r) => r.id === row.dataset.id);
    if (it?.data) openDeck(it.data);
    else openFromComputer();
  }));
}

function openDeck(d) {
  deck = JSON.parse(JSON.stringify(d));
  activeSlideIdx = 0;
  selectedElId = null;
  allEls = false;
  $('#deckTitle').value = deck.title || 'Presentation1';
  $('#startScreen').hidden = true;
  $('#editorShell').hidden = false;
  exitPdfMode();
  render();
  requestAnimationFrame(syncSlideRulers);
  IngUnApp.path = IngUnApp.takeOpened();
  markSaved();
}

function goHome() {
  deck.title = $('#deckTitle').value.trim() || 'Presentation1';
  saveRecent(deck);
  $('#editorShell').hidden = true;
  $('#startScreen').hidden = false;
  renderRecents();
}

$$('.tpl-card').forEach((c) => c.addEventListener('click', () => {
  if (c.dataset.tpl === 'pdf') { openDeck(TEMPLATES.blank()); openFromComputer(); return; }
  openDeck((TEMPLATES[c.dataset.tpl] || TEMPLATES.blank)());
}));
$$('.snav-btn[data-snav]').forEach((b) => b.addEventListener('click', () => {
  if (b.dataset.snav === 'new') openDeck(TEMPLATES.blank());
  if (b.dataset.snav === 'open') openFromComputer();
}));
$$('.rectab').forEach((b) => b.addEventListener('click', () => {
  activeRecTab = b.dataset.rectab;
  $$('.rectab').forEach((x) => x.classList.toggle('active', x === b));
  renderRecents();
}));
$('#startOpenBtn').addEventListener('click', () => openFromComputer());
$('#startBtnPdf').addEventListener('click', () => openFromComputer());
$('#startBtnShortcuts').addEventListener('click', showShortcuts);
$('#btnBackHome').addEventListener('click', goHome);
$('#btnFileHome').addEventListener('click', goHome);

function activeSlide() { return deck.slides[activeSlideIdx]; }

// Pixel-Synchronized Slide Rulers (33.8 cm x 19.0 cm 16:9 widescreen, synced to canvas rect!)
function buildSlideRulers() {
  const wCm = 33.8, hCm = 19.0;
  let h = `<div class="ruler-h-inner" id="kuiHRulerInner">`;
  for (let cm = 0; cm <= 33; cm++) {
    const pct = (cm / wCm) * 100;
    const maj = cm % 2 === 0;
    h += `<div class="tick ${maj ? 'major' : ''}" style="left:${pct}%"></div>`;
    if (maj && cm > 0) h += `<div class="rnum" style="left:${pct}%">${cm}</div>`;
  }
  h += `</div>`;
  $('#kuiHRuler').innerHTML = h;

  let v = '';
  for (let cm = 0; cm <= 19; cm++) {
    const pct = (cm / hCm) * 100;
    const maj = cm % 2 === 0;
    v += `<div class="vt ${maj ? 'major' : ''}" style="top:${pct}%"></div>`;
    if (maj && cm > 0) v += `<div class="vnum" style="top:${pct}%">${cm}</div>`;
  }
  $('#kuiVRuler').innerHTML = v;
  requestAnimationFrame(syncSlideRulers);
}

function syncSlideRulers() {
  const cv = $('#slideCanvas');
  if (!cv || $('#slideWrap').hidden) return;
  const r = cv.getBoundingClientRect();
  const hb = $('#kuiHRuler')?.getBoundingClientRect();
  const hi = $('#kuiHRulerInner');
  if (hb && hi && r.width > 20) {
    hi.style.left = `${r.left - hb.left}px`;
    hi.style.width = `${r.width}px`;
  }
  const vb = $('#kuiVRulerWrap')?.getBoundingClientRect();
  const vi = $('#kuiVRuler');
  if (vb && vi && r.height > 20) {
    vi.style.top = `${r.top - vb.top}px`;
    vi.style.height = `${r.height}px`;
  }
}
$('#slideWrap').addEventListener('scroll', syncSlideRulers);
window.addEventListener('resize', syncSlideRulers);

function renderThumbs() {
  $('#thumbList').innerHTML = deck.slides.map((s, i) => `
    <div class="thumb-card ${i === activeSlideIdx ? 'active' : ''}" data-sidx="${i}">
      <span class="thumb-num">${i + 1}</span>
      <div class="thumb-preview" style="background:${s.background}">
        <b style="color:${s.background === '#0f172a' ? '#fff' : '#0f172a'}">${escapeHtml(s.title || `สไลด์ ${i + 1}`)}</b>
      </div>
    </div>`).join('');
  $$('.thumb-card').forEach((c) => c.addEventListener('click', () => {
    activeSlideIdx = Number(c.dataset.sidx);
    selectedElId = null;
    allEls = false;
    exitPdfMode();
    render();
  }));
}

function renderSlideInto(container, slide, interactive) {
  container.style.background = slide.background;
  const scale = interactive ? zoomPct / 100 : 1;
  container.innerHTML = slide.elements.map((el) => {
    const isSel = interactive && (allEls || el.id === selectedElId);
    const style = [
      `left:${el.x}%`, `top:${el.y}%`, `width:${el.width}%`, `height:${el.height}%`,
      `background:${el.bg_color}`, `color:${el.text_color}`,
      `font-size:${(el.font_size || 22) * scale}px`,
      `font-weight:${el.bold ? '700' : '400'}`,
      `line-height:${el.line_height || 1.25}`,
      `font-family:'${el.font_family || 'Sarabun'}','TH SarabunPSK',sans-serif`,
      `justify-content:${el.align === 'center' ? 'center' : el.align === 'right' ? 'flex-end' : 'flex-start'}`,
      `text-align:${el.align === 'thai_distribute' ? 'justify' : el.align}`,
      `border-radius:${el.border_radius}px`, `white-space:pre-wrap`,
    ].join(';');
    const content = el.image_url
      ? `<img src="${el.image_url}" style="width:100%;height:100%;object-fit:contain;pointer-events:none;" />`
      : escapeHtml(el.text);
    return `<div class="s-el ${isSel ? 'selected' : ''}" data-id="${el.id}" style="${style}">${content}${isSel && !allEls ? '<span class="resize-handle" data-resize="1"></span>' : ''}</div>`;
  }).join('');

  if (!interactive) return;

  container.addEventListener('pointerdown', (ev) => {
    if (ev.target === container) {
      selectedElId = null;
      allEls = false;
      container.querySelectorAll('.s-el').forEach((n) => n.classList.remove('selected'));
      container.querySelectorAll('.resize-handle').forEach((h) => h.remove());
    }
  });

  container.querySelectorAll('.s-el').forEach((node) => {
    // Pointer events work for mouse, touch and pen alike.
    node.addEventListener('pointerdown', (ev) => {
      if (node.isContentEditable) return;
      if (ev.button > 0) return;
      ev.stopPropagation();
      const el = slide.elements.find((x) => x.id === node.dataset.id);
      if (!el) return;
      const isResize = ev.target.dataset?.resize === '1';
      if (selectedElId !== el.id && !isResize) {
        selectedElId = el.id;
        allEls = false;
        syncInspector(el);
        render();
        return;
      }
      syncInspector(el);
      pushUndo();
      const rect = container.getBoundingClientRect();
      const startX = ev.clientX, startY = ev.clientY;
      const origX = el.x, origY = el.y, origW = el.width, origH = el.height;
      let moved = false;
      if (ev.pointerType !== 'mouse') ev.preventDefault();

      const onMove = (me) => {
        if (Math.abs(me.clientX - startX) + Math.abs(me.clientY - startY) > 4) moved = true;
        const dxPct = ((me.clientX - startX) / rect.width) * 100;
        const dyPct = ((me.clientY - startY) / rect.height) * 100;
        if (isResize) {
          el.width = Math.max(8, Math.min(100 - origX, origW + dxPct));
          el.height = Math.max(6, Math.min(100 - origY, origH + dyPct));
          node.style.width = `${el.width}%`;
          node.style.height = `${el.height}%`;
        } else {
          el.x = Math.max(0, Math.min(96, origX + dxPct));
          el.y = Math.max(0, Math.min(96, origY + dyPct));
          node.style.left = `${el.x}%`;
          node.style.top = `${el.y}%`;
        }
      };
      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        window.removeEventListener('pointercancel', onUp);
        if ($('#chkAutoSave').checked) saveRecent(deck);
        // As in PowerPoint, a click (or tap) on the selected box without dragging starts
        // typing in it, with the cursor where it was clicked.
        if (!moved && !isResize && !el.image_url) {
          node.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
          const at = document.caretRangeFromPoint?.(ev.clientX, ev.clientY);
          if (at && node.contains(at.startContainer)) {
            const sel = window.getSelection();
            sel.removeAllRanges();
            sel.addRange(at);
          }
        }
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
      window.addEventListener('pointercancel', onUp);
    });

    node.addEventListener('dblclick', () => {
      if (node.isContentEditable) return; // already typing in it
      const el = slide.elements.find((x) => x.id === node.dataset.id);
      if (!el || el.image_url) return;
      pushUndo();
      node.querySelector('.resize-handle')?.remove();
      node.contentEditable = 'true';
      node.focus();
      node.addEventListener('blur', () => {
        node.contentEditable = 'false';
        el.text = node.innerText;
        render();
      }, { once: true });
    });
  });
}

function syncInspector(el) {
  if (el.bg_color?.startsWith('#')) $('#elBg').value = el.bg_color;
  if (el.text_color?.startsWith('#')) $('#elColor').value = el.text_color;
  $('#elSize').value = Math.round(el.font_size || 22);
  if (el.font_family) {
    if (window.IngUnSharedFonts?.pick) IngUnSharedFonts.pick($('#elFont'), el.font_family);
    else $('#elFont').value = el.font_family;
  }
  if (el.line_height) $('#elLineHeight').value = String(el.line_height);
  $('#btnElBold').classList.toggle('active', !!el.bold);
}

function render() {
  renderThumbs();
  renderSlideInto($('#slideCanvas'), activeSlide(), true);
  $('#speakerNotes').value = activeSlide().notes || '';
  $('#sbSlide').textContent = `สไลด์ ${activeSlideIdx + 1} จาก ${deck.slides.length}`;
  requestAnimationFrame(syncSlideRulers);
}

function exitPdfMode() {
  $('#pdfPanel').hidden = true;
  $('#slideWrap').hidden = false;
  $('#notesBar').hidden = false;
  $('#sbMode').textContent = 'โหมดออกแบบสไลด์';
}

function enterPdfMode(info) {
  pdfInspectState = info;
  $('#slideWrap').hidden = true;
  $('#notesBar').hidden = true;
  $('#pdfPanel').hidden = false;
  $('#sbMode').textContent = 'โหมดตรวจต้นทาง & แก้ไข PDF';
  $('#pdfMetaCard').innerHTML = `
    <div><div class="lbl">โปรแกรมต้นทางที่ตรวจพบ</div><div class="val">${escapeHtml(info.source_display_name)}</div></div>
    <div><div class="lbl">เวอร์ชัน / จำนวนหน้า</div><div class="val">PDF ${escapeHtml(info.pdf_version)} • ${info.page_count} หน้า</div></div>
    <div><div class="lbl">ความแม่นยำ</div><div class="val">${escapeHtml(info.confidence)}</div></div>
    <div><div class="lbl">แนวทางแก้ไขแนะนำ</div><div class="val">${escapeHtml(info.edit_strategy)}</div></div>`;
  const blocks = info.blocks || [];
  $('#pdfBlocks').innerHTML = blocks.length
    ? blocks.map((b, i) => `<div class="pdf-blk"><small>หน้า ${b.page} • บล็อก ${i + 1}</small><textarea rows="2">${escapeHtml(b.text)}</textarea></div>`).join('')
    : `<div class="pdf-blk"><small>ไม่พบบล็อกข้อความดิบ สามารถพิมพ์ข้อความใหม่ได้</small><textarea rows="3"></textarea></div>`;
}

// On a computer the system's Open dialog is used, so the file's place is known and Save
// writes back to it (ingun-app.js); elsewhere the browser's file picker.
async function openFromComputer() {
  if (!IngUnApp.desktop) return $('#fileInput').click();
  try {
    const file = await IngUnApp.open('งานนำเสนอ PowerPoint หรือ PDF', ['pptx', 'ppt', 'pptm', 'potx', 'potm', 'ppsx', 'ppsm', 'pdf']);
    if (file) await handleOpenFile(file);
    IngUnApp.takeOpened(); // if the file could not be shown, the next document has no file
  } catch (e) {
    showToast(`เปิดไฟล์ไม่สำเร็จ: ${e}`);
  }
}

// What was last saved (or opened), to know whether closing needs to ask.
let savedState = null;
const stateNow = () => JSON.stringify(deck);
function markSaved() { savedState = stateNow(); }

async function handleOpenFile(file) {
  if (!file) return;
  const ext = (file.name.split('.').pop() || '').toLowerCase();
  const buf = new Uint8Array(await file.arrayBuffer());
  const b64 = b64FromBytes(buf);
  const title = file.name.replace(/\.[^.]+$/, '');
  if (!invoke) return showToast('กรุณาเปิดผ่านแอป IngUn Kui.app');
  if (ext === 'pdf') {
    if ($('#editorShell').hidden) openDeck(TEMPLATES.blank());
    $('#deckTitle').value = title;
    try {
      const info = await invoke('pdf_inspect_base64', { base64Data: b64 });
      enterPdfMode(info);
      showToast(`ตรวจพบ PDF สร้างจาก ${info.source_display_name}`);
    } catch (e) { showToast(`เปิด PDF ไม่สำเร็จ: ${e}`); }
    return;
  }
  if (ext === 'ppt') {
    const info = await invoke('legacy_inspect_base64', { extension: ext, base64Data: b64 });
    showToast(`ตรวจไฟล์ .ppt (${info.container_type}) ดึงข้อความ ${info.extracted_strings?.length || 0} รายการ`);
    return;
  }
  try {
    const d = await invoke('kui_import_pptx', { base64Data: b64 });
    d.title = title;
    openDeck(d);
    saveRecent(d);
    showToast(`นำเข้า ${file.name} (${d.slides.length} สไลด์) สำเร็จ`);
  } catch (e) { showToast(`เปิด .pptx ไม่สำเร็จ: ${e}`); }
}

async function savePptx(toDisk = false) {
  // On a computer: back to the open file, or (the first time, or Save As) where the
  // user chooses. Answers true once saved.
  deck.title = $('#deckTitle').value.trim() || 'Presentation1';
  saveRecent(deck);
  if (!invoke) { showToast('บันทึกในรายการล่าสุดแล้ว'); return false; }
  const b64 = await invoke('kui_export_pptx', { deck });
  if (IngUnApp.desktop) {
    const dest = await IngUnApp.save({ title: deck.title, kind: 'pptx', base64: b64, saveAs: toDisk });
    if (!dest) return false;
    deck.title = IngUnApp.titleFromPath(dest);
    $('#deckTitle').value = deck.title;
    showToast(`บันทึกแล้วที่ ${dest}`);
  } else if (toDisk) {
    const dest = await invoke('kui_save_file_dialog', { filename: `${deck.title}.pptx`, base64Data: b64 });
    showToast(`บันทึกแล้วที่ ${dest}`);
  } else {
    downloadBase64(b64, `${deck.title}.pptx`, 'application/vnd.openxmlformats-officedocument.presentationml.presentation');
    showToast('บันทึก .pptx สำเร็จ');
  }
  $('#deckStatus').textContent = 'บันทึกแล้ว';
  markSaved();
  return true;
}

// ---- Print and Export PDF (ingun-print.js) ------------------------------------
// One slide per page, at the slide's own size (16:9), drawn as it shows at 100%.
function printJob() {
  deck.title = $('#deckTitle').value.trim() || 'Presentation1';
  return {
    title: deck.title,
    page: { width: '860px', height: '483.75px', margin: '0' },
    build() {
      if (!deck.slides.length) { showToast('ยังไม่มีสไลด์ให้พิมพ์'); return null; }
      const box = document.createElement('div');
      deck.slides.forEach((slide) => {
        const page = document.createElement('div');
        page.className = 'slide-canvas ip-page';
        page.style.cssText = 'width:860px;height:482.75px;aspect-ratio:auto;border-radius:0;';
        renderSlideInto(page, slide, false);
        box.appendChild(page);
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
  } catch (e) { showToast(`ส่งออก PDF ไม่สำเร็จ: ${e}`); }
}

async function printDeck() {
  try { await IngUnPrint.print(printJob()); } catch (e) { showToast(`พิมพ์ไม่สำเร็จ: ${e}`); }
}

async function saveEditedPdf() {
  if (!invoke || !pdfInspectState) return showToast('กรุณาเปิดไฟล์ PDF ก่อน');
  const blocks = [...$$('#pdfBlocks textarea')].map((ta, i) => ({ id: `b${i + 1}`, page: 1, text: ta.value, x: 48, y: 760 - i * 40, editable: true }));
  const b64 = await invoke('pdf_save_edited_blocks', { title: $('#deckTitle').value, creatorHint: pdfInspectState.source_display_name || 'IngUn Kui', blocks });
  downloadBase64(b64, `${$('#deckTitle').value}-edited.pdf`, 'application/pdf');
  showToast('บันทึก PDF ที่แก้ไขแล้วสำเร็จ');
}

function addElement(el) {
  pushUndo();
  exitPdfMode();
  const obj = { id: uid(), line_height: 1.25, font_family: 'Sarabun', ...el };
  activeSlide().elements.push(obj);
  selectedElId = obj.id;
  allEls = false;
  syncInspector(obj);
  render();
}

// Ribbon controls
$$('.rtab').forEach((b) => b.addEventListener('click', () => {
  $$('.rtab').forEach((x) => x.classList.toggle('active', x === b));
  $$('.rpanel').forEach((p) => p.classList.toggle('active', p.dataset.panel === b.dataset.tab));
}));

function addSlide() {
  pushUndo();
  deck.slides.push({
    id: uid(), title: `สไลด์ ${deck.slides.length + 1}`, background: '#ffffff', notes: '',
    elements: [
      { id: uid(), kind: 'text', x: 8, y: 12, width: 84, height: 14, text: 'หัวข้อสไลด์ใหม่', bg_color: 'transparent', text_color: '#201f1e', font_size: 32, bold: true, align: 'left', border_radius: 0, line_height: 1.25, font_family: 'Sarabun' },
      { id: uid(), kind: 'text', x: 8, y: 30, width: 84, height: 40, text: 'ดับเบิลคลิกเพื่อพิมพ์ข้อความ หรือดึงจุดมุมขวาล่างเพื่อปรับขนาดกล่อง', bg_color: 'transparent', text_color: '#475569', font_size: 20, bold: false, align: 'left', border_radius: 0, line_height: 1.3, font_family: 'Sarabun' },
    ],
  });
  activeSlideIdx = deck.slides.length - 1;
  exitPdfMode();
  render();
}
$('#btnAddSlide').addEventListener('click', addSlide);
$('#btnThumbAdd').addEventListener('click', addSlide);
$('#btnDupSlide').addEventListener('click', () => {
  pushUndo();
  const copy = JSON.parse(JSON.stringify(activeSlide()));
  copy.id = uid();
  copy.elements.forEach((e) => (e.id = uid()));
  deck.slides.splice(activeSlideIdx + 1, 0, copy);
  activeSlideIdx++;
  render();
});
$('#btnDelSlide').addEventListener('click', () => {
  if (deck.slides.length <= 1) return showToast('ต้องมีอย่างน้อย 1 สไลด์');
  pushUndo();
  deck.slides.splice(activeSlideIdx, 1);
  activeSlideIdx = Math.max(0, activeSlideIdx - 1);
  render();
});

$('#btnAddText').addEventListener('click', () => addElement({ kind: 'text', x: 14, y: 22, width: 44, height: 16, text: 'กล่องข้อความใหม่', bg_color: 'transparent', text_color: '#0f172a', font_size: 24, bold: false, align: 'left', border_radius: 0 }));
$('#btnAddCard').addEventListener('click', () => addElement({ kind: 'shape', x: 20, y: 28, width: 34, height: 34, text: 'การ์ดข้อมูลสวยๆ', bg_color: '#ffedd5', text_color: '#9a3412', font_size: 20, bold: true, align: 'center', border_radius: 16 }));
$('#btnAddBadge').addEventListener('click', () => addElement({ kind: 'badge', x: 10, y: 10, width: 26, height: 10, text: '★ ไฮไลต์สำคัญ', bg_color: '#d24726', text_color: '#ffffff', font_size: 16, bold: true, align: 'center', border_radius: 999 }));
$('#btnAddChart').addEventListener('click', () => addElement({ kind: 'chart_placeholder', x: 18, y: 28, width: 42, height: 40, text: '📊 แผนภูมิสรุป\n▁ ▃ ▅ █\nQ1  Q2  Q3  Q4', bg_color: '#fff1f2', text_color: '#9f1239', font_size: 19, bold: true, align: 'center', border_radius: 14 }));
$('#btnInsTitle').addEventListener('click', () => addElement({ kind: 'text', x: 8, y: 10, width: 84, height: 16, text: 'หัวข้อขนาดใหญ่', bg_color: 'transparent', text_color: '#a93216', font_size: 38, bold: true, align: 'left', border_radius: 0 }));
$('#btnInsBody').addEventListener('click', () => addElement({ kind: 'text', x: 8, y: 30, width: 78, height: 24, text: 'รายละเอียดภาษาไทยจัดระยะบรรทัดและช่องไฟได้อิสระ', bg_color: 'transparent', text_color: '#334155', font_size: 20, bold: false, align: 'left', border_radius: 0 }));
$('#btnInsCallout').addEventListener('click', () => addElement({ kind: 'shape', x: 12, y: 58, width: 76, height: 18, text: '💡 เคล็ดลับ: ดึงสี่เหลี่ยมมุมขวาล่างของกล่องเพื่อย่อ/ขยายขนาด', bg_color: '#fef3c7', text_color: '#92400e', font_size: 18, bold: true, align: 'center', border_radius: 12 }));
$('#btnInsStep').addEventListener('click', () => addElement({ kind: 'shape', x: 10, y: 40, width: 80, height: 20, text: '① เตรียมข้อมูล   →   ② ออกแบบสไลด์   →   ③ นำเสนอ / ส่งออก PDF', bg_color: '#e0f2fe', text_color: '#075985', font_size: 20, bold: true, align: 'center', border_radius: 14 }));
$('#btnInsImg').addEventListener('click', () => $('#slideImgInput').click());
$('#slideImgInput').addEventListener('change', (e) => {
  const f = e.target.files?.[0];
  if (!f) return;
  const r = new FileReader();
  r.onload = () => addElement({ kind: 'shape', x: 24, y: 20, width: 42, height: 50, text: '', image_url: r.result, bg_color: 'transparent', text_color: '#000', font_size: 16, bold: false, align: 'center', border_radius: 8 });
  r.readAsDataURL(f);
});

function mutateEl(fn) {
  if (allEls) {
    pushUndo();
    activeSlide().elements.forEach(fn);
    render();
    return;
  }
  if (!selectedElId) return showToast('คลิกเลือกวัตถุบนสไลด์ก่อน');
  const el = activeSlide().elements.find((x) => x.id === selectedElId);
  if (!el) return;
  pushUndo();
  fn(el);
  render();
}
$('#elFont').addEventListener('change', (e) => mutateEl((x) => (x.font_family = e.target.value)));
$('#elSize').addEventListener('change', (e) => mutateEl((x) => (x.font_size = Number(e.target.value) || 22)));
$('#elLineHeight').addEventListener('change', (e) => mutateEl((x) => (x.line_height = Number(e.target.value) || 1.25)));
$('#elBg').addEventListener('input', (e) => mutateEl((x) => (x.bg_color = e.target.value)));
$('#elColor').addEventListener('input', (e) => mutateEl((x) => (x.text_color = e.target.value)));
$('#btnElBold').addEventListener('click', () => mutateEl((x) => (x.bold = !x.bold)));
$$('[data-align]').forEach((b) => b.addEventListener('click', () => mutateEl((x) => (x.align = b.dataset.align))));
$('#btnElDel').addEventListener('click', () => {
  if (!selectedElId && !allEls) return;
  pushUndo();
  activeSlide().elements = allEls ? [] : activeSlide().elements.filter((x) => x.id !== selectedElId);
  selectedElId = null;
  allEls = false;
  render();
});

$$('.theme-swatch').forEach((s) => s.addEventListener('click', () => { pushUndo(); activeSlide().background = s.dataset.bg; render(); }));
$('#speakerNotes').addEventListener('input', (e) => (activeSlide().notes = e.target.value));

$('#chkRulers').addEventListener('change', (e) => {
  $('#kuiHRulerRow').hidden = !e.target.checked;
  $('#kuiVRulerWrap').hidden = !e.target.checked;
});
$('#chkGuides').addEventListener('change', (e) => $('#slideCanvas').classList.toggle('show-guides', e.target.checked));

function setZoom(v) {
  zoomPct = Math.max(25, Math.min(200, Number(v) || 100));
  document.documentElement.style.setProperty('--zoom', String(zoomPct / 100));
  $('#zoomRange').value = String(zoomPct);
  $('#sbZoom').textContent = `${zoomPct}%`;
  render();
}
$('#zoomRange').addEventListener('input', (e) => setZoom(e.target.value));
$('#btnZoomOut').addEventListener('click', () => setZoom(zoomPct - 10));
$('#btnZoomIn').addEventListener('click', () => setZoom(zoomPct + 10));
$('#btnZoom100').addEventListener('click', () => setZoom(100));

// Slideshow
let showIdx = 0;
function openShow() { showIdx = activeSlideIdx; $('#slideshow').hidden = false; updateShow(); }
function updateShow() { renderSlideInto($('#showStage'), deck.slides[showIdx], false); $('#showIdx').textContent = `${showIdx + 1} / ${deck.slides.length}`; }
['#btnStartShow', '#btnStartShow2'].forEach((id) => $(id).addEventListener('click', openShow));
$('#showPrev').addEventListener('click', () => { showIdx = Math.max(0, showIdx - 1); updateShow(); });
$('#showNext').addEventListener('click', () => { showIdx = Math.min(deck.slides.length - 1, showIdx + 1); updateShow(); });
$('#showExit').addEventListener('click', () => ($('#slideshow').hidden = true));

function showShortcuts() {
  $('#guideTitle').textContent = '⌨️ คีย์ลัดทั้งหมดใน IngUn Kui (รองรับ Ctrl และ Command ⌘)';
  $('#guideBody').innerHTML = `<div class="guide-box"><ul>
    <li><b>⌘/Ctrl + S:</b> บันทึก .pptx • <b>⌘/Ctrl + Shift + S:</b> ส่งออก PDF</li>
    <li><b>⌘/Ctrl + O:</b> เปิดไฟล์ .pptx / .pdf • <b>⌘/Ctrl + N:</b> งานนำเสนอใหม่ • <b>⌘/Ctrl + P:</b> พิมพ์</li>
    <li><b>⌘/Ctrl + M:</b> เพิ่มสไลด์ใหม่ • <b>⌘/Ctrl + D:</b> ทำซ้ำสไลด์</li>
    <li><b>⌘/Ctrl + Z / Y:</b> เลิกทำ / ทำซ้ำ</li>
    <li><b>⌘/Ctrl + + / - / 0:</b> ขยาย / ย่อ / รีเซ็ตขนาดสไลด์ 100% (หรือ ⌘/Ctrl + หมุนลูกกลิ้งเมาส์)</li>
    <li><b>F5 / ⌘+Enter:</b> เริ่มนำเสนอเต็มจอ • <b>Esc:</b> ออกจากโหมดนำเสนอ</li>
    <li><b>ลูกศร ⬆️⬇️⬅️➡️:</b> เลื่อนตำแหน่งวัตถุที่เลือกละเอียด (หรือเปลี่ยนสไลด์ขณะนำเสนอ) • <b>Delete:</b> ลบวัตถุ</li>
  </ul></div>`;
  $('#guideModal').hidden = false;
}
$('#btnHelpShortcuts').addEventListener('click', showShortcuts);
$('#btnCloseGuide').addEventListener('click', () => ($('#guideModal').hidden = true));

['#btnOpenFile', '#btnFileOpen', '#btnOpenPdf'].forEach((id) => $(id).addEventListener('click', () => openFromComputer()));
$('#fileInput').addEventListener('change', (e) => { handleOpenFile(e.target.files?.[0]); e.target.value = ''; });
['#btnQuickSave', '#btnSavePptx', '#btnFileSave'].forEach((id) => $(id).addEventListener('click', () => savePptx(false)));
$('#btnFileSaveDisk').addEventListener('click', () => savePptx(true));
['#btnExportPdf', '#btnExportPdf2', '#btnFilePdf'].forEach((id) => $(id).addEventListener('click', exportPdf));
['#btnPrint', '#btnFilePrint'].forEach((id) => $(id).addEventListener('click', printDeck));
$('#btnUndo').addEventListener('click', undo);
$('#btnRedo').addEventListener('click', redo);
$('#btnSaveEditedPdf').addEventListener('click', saveEditedPdf);
$('#btnClosePdfMode').addEventListener('click', exitPdfMode);
$('#btnNewDeck').addEventListener('click', () => openDeck(TEMPLATES.blank()));

// Rich ScreenTips
function initScreenTips() {
  $$('[title]').forEach((el) => { el.dataset.tip = el.getAttribute('title'); el.removeAttribute('title'); });
  const tipEl = $('#officeTooltip');
  let timer = null;
  document.addEventListener('mouseover', (e) => {
    const t = e.target.closest?.('[data-tip]');
    if (!t?.dataset.tip) return;
    clearTimeout(timer);
    timer = setTimeout(() => {
      const [head, ...rest] = t.dataset.tip.split('—');
      const desc = rest.join('—').trim();
      const km = head.match(/\(([^)]*(?:Cmd|Ctrl|⌘|F5|Delete)[^)]*)\)/i);
      const clean = head.replace(/\(([^)]*(?:Cmd|Ctrl|⌘|F5|Delete)[^)]*)\)/i, '').trim();
      tipEl.innerHTML = `<div class="ot-head"><span>${escapeHtml(clean)}</span>${km ? `<span class="ot-kbd">${escapeHtml(km[1])}</span>` : ''}</div>${desc ? `<div class="ot-desc">${escapeHtml(desc)}</div>` : ''}`;
      tipEl.hidden = false;
      const r = t.getBoundingClientRect();
      tipEl.style.left = `${Math.max(8, Math.min(window.innerWidth - 290, r.left))}px`;
      tipEl.style.top = `${r.bottom + 72 > window.innerHeight ? Math.max(8, r.top - 56) : r.bottom + 6}px`;
    }, 140);
  });
  document.addEventListener('mouseout', (e) => { if (e.target.closest?.('[data-tip]')) { clearTimeout(timer); tipEl.hidden = true; } });
  document.addEventListener('mousedown', () => { clearTimeout(timer); tipEl.hidden = true; });
}

// Complete Hotkeys
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    $('#slideshow').hidden = true;
    $('#guideModal').hidden = true;
    return;
  }
  if (!$('#slideshow').hidden) {
    if (e.key === 'ArrowRight' || e.key === ' ') { e.preventDefault(); $('#showNext').click(); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); $('#showPrev').click(); }
    return;
  }
  // Matched by the physical key (event.code): works with the Thai keyboard layout and
  // with Cmd on a Mac as well as Ctrl on Windows and Linux.
  const K = (key, o) => IngUnApp.is(e, key, o);
  if (e.code === 'F12' && !$('#editorShell').hidden) { e.preventDefault(); savePptx(true); return; }
  if (e.metaKey || e.ctrlKey) {
    if (K('O')) { e.preventDefault(); openFromComputer(); return; }
    if (K('N')) { e.preventDefault(); openDeck(TEMPLATES.blank()); return; }
    // Typing in a box: its own undo and text shortcuts.
    const typing = ['INPUT', 'TEXTAREA'].includes(document.activeElement?.tagName) || document.activeElement?.isContentEditable;
    if (K('A')) {
      // Select all: the text being typed, or every box on the slide; never the menus.
      if (typing) return;
      e.preventDefault();
      if ($('#editorShell').hidden) return;
      selectedElId = null;
      allEls = activeSlide().elements.length > 0;
      render();
      return;
    }
    if ($('#editorShell').hidden) return;
    if (K('S', { shift: true })) { e.preventDefault(); exportPdf(); }
    else if (K('S')) { e.preventDefault(); savePptx(false); }
    else if (K('P')) { e.preventDefault(); printDeck(); }
    else if (e.key === 'Enter') { e.preventDefault(); openShow(); }
    else if (typing) return;
    else if (K('M')) { e.preventDefault(); addSlide(); }
    else if (K('D')) { e.preventDefault(); $('#btnDupSlide').click(); }
    else if (K('Z', { shift: true }) || K('Y')) { e.preventDefault(); redo(); }
    else if (K('Z')) { e.preventDefault(); undo(); }
    else if (K('B')) { e.preventDefault(); $('#btnElBold').click(); }
    else if (K('L')) { e.preventDefault(); mutateEl((x) => (x.align = 'left')); }
    else if (K('E')) { e.preventDefault(); mutateEl((x) => (x.align = 'center')); }
    else if (K('R')) { e.preventDefault(); mutateEl((x) => (x.align = 'right')); }
    else if (K('Equal') || K('Equal', { shift: true }) || e.code === 'NumpadAdd') { e.preventDefault(); setZoom(zoomPct + 10); }
    else if (K('Minus') || e.code === 'NumpadSubtract') { e.preventDefault(); setZoom(zoomPct - 10); }
    else if (K('0') || e.code === 'Numpad0') { e.preventDefault(); setZoom(100); }
    return;
  }
  if ($('#editorShell').hidden) return;
  if (e.key === 'F5') { e.preventDefault(); openShow(); return; }
  const tag = document.activeElement?.tagName;
  if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA' || document.activeElement?.isContentEditable) return;
  if ((e.key === 'Delete' || e.key === 'Backspace') && (selectedElId || allEls)) { e.preventDefault(); $('#btnElDel').click(); }
  else if ((selectedElId || allEls) && ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) {
    e.preventDefault();
    mutateEl((el) => {
      if (e.key === 'ArrowUp') el.y = Math.max(0, el.y - 1);
      if (e.key === 'ArrowDown') el.y = Math.min(95, el.y + 1);
      if (e.key === 'ArrowLeft') el.x = Math.max(0, el.x - 1);
      if (e.key === 'ArrowRight') el.x = Math.min(95, el.x + 1);
    });
  }
});

window.addEventListener('wheel', (e) => {
  if ((e.metaKey || e.ctrlKey) && !$('#editorShell').hidden) {
    e.preventDefault();
    setZoom(zoomPct + (e.deltaY < 0 ? 10 : -10));
  }
}, { passive: false });

const h = new Date().getHours();
$('#startGreeting').textContent = h < 12 ? 'สวัสดีตอนเช้า' : h < 18 ? 'สวัสดีตอนบ่าย' : 'สวัสดีตอนเย็น';
buildSlideRulers();
renderRecents();
initScreenTips();

// Closing the window with unsaved changes asks first (ingun-app.js).
IngUnApp.guardClose({
  isDirty: () => !$('#editorShell').hidden && savedState != null && stateNow() !== savedState,
  save: () => savePptx(false),
  name: () => $('#deckTitle').value.trim() || 'Presentation1',
});
