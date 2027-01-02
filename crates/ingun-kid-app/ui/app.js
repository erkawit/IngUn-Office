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

function colLetters(idx) {
  let s = '', n = idx + 1;
  while (n > 0) { const rem = (n - 1) % 26; s = String.fromCharCode(65 + rem) + s; n = Math.floor((n - 1) / 26); }
  return s;
}

function parseAddr(addr) {
  const m = String(addr).match(/^([A-Z]+)(\d+)$/);
  if (!m) return { r: 0, c: 0 };
  let c = 0;
  for (const ch of m[1]) c = c * 26 + (ch.charCodeAt(0) - 64);
  return { r: parseInt(m[2], 10) - 1, c: c - 1 };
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

function makeCell(raw, value = raw, opts = {}) {
  return {
    raw: String(raw ?? ''), value: String(value ?? ''),
    bold: !!opts.bold, italic: !!opts.italic,
    color: opts.color || null, bg: opts.bg || null,
    // No alignment set is Excel's General (numbers right, text left); no wrapping.
    align: opts.align || null, wrap_thai: opts.wrap_thai ?? false,
    num_fmt: opts.num_fmt || null, font_size: opts.font_size || null,
    font_family: opts.font_family || null,
    has_border: opts.has_border ?? false,
  };
}

const TEMPLATES = {
  blank: () => ({
    title: 'Book1', author: 'IngUn Kid User', source_format: 'xlsx',
    sheets: [{ name: 'Sheet1', merges: [], col_widths: {}, row_heights: {}, max_row: 50, max_col: 18, cells: {} }],
  }),
  budget: () => ({
    title: 'บัญชีขอเบิกจ่ายเงิน', author: 'IngUn Kid User', source_format: 'xlsx',
    sheets: [{
      name: 'เบิกจ่าย',
      merges: [{ start_row: 0, start_col: 0, end_row: 0, end_col: 5 }],
      col_widths: { 0: 64, 1: 140, 2: 240, 3: 120, 4: 130, 5: 220 },
      row_heights: { 0: 34, 1: 28 }, max_row: 45, max_col: 16,
      cells: {
        A1: makeCell('บัญชีขอเบิกจ่ายเงินงบประมาณ', undefined, { bold: true, align: 'center', font_size: 17, bg: '#ecfdf5', has_border: true }),
        A2: makeCell('ลำดับ', undefined, { bold: true, align: 'center', bg: '#f0fdf4', has_border: true }),
        B2: makeCell('เลขที่เอกสาร', undefined, { bold: true, align: 'center', bg: '#f0fdf4', has_border: true }),
        C2: makeCell('รายการ', undefined, { bold: true, align: 'center', bg: '#f0fdf4', has_border: true }),
        D2: makeCell('จำนวน', undefined, { bold: true, align: 'center', bg: '#f0fdf4', has_border: true }),
        E2: makeCell('จำนวนเงิน', undefined, { bold: true, align: 'center', bg: '#f0fdf4', has_border: true }),
        F2: makeCell('ตัวอักษร (BAHTTEXT)', undefined, { bold: true, align: 'center', bg: '#f0fdf4', has_border: true }),
        A3: makeCell('1', '1', { align: 'center', has_border: true }),
        B3: makeCell('ผบE1571/69', undefined, { align: 'center', has_border: true }),
        C3: makeCell('ค่าส่งคำคู่ความ', undefined, { has_border: true }),
        D3: makeCell('1', '1', { align: 'right', has_border: true }),
        E3: makeCell('850', '850.00', { align: 'right', num_fmt: '#,##0.00', has_border: true }),
        F3: makeCell('=BAHTTEXT(E3)', 'แปดร้อยห้าสิบบาทถ้วน', { has_border: true }),
        C4: makeCell('รวมทั้งสิ้น', undefined, { bold: true, align: 'right', bg: '#f0fdf4', has_border: true }),
        E4: makeCell('=SUM(E3:E3)', '850.00', { bold: true, align: 'right', bg: '#f0fdf4', num_fmt: '#,##0.00', has_border: true }),
        F4: makeCell('=BAHTTEXT(E4)', 'แปดร้อยห้าสิบบาทถ้วน', { bold: true, bg: '#f0fdf4', has_border: true }),
      },
    }],
  }),
  invoice: () => ({
    title: 'ใบเสนอราคา-IngUn', author: 'IngUn Kid User', source_format: 'xlsx',
    sheets: [{
      name: 'ใบเสนอราคา',
      merges: [{ start_row: 0, start_col: 0, end_row: 0, end_col: 4 }],
      col_widths: { 0: 68, 1: 230, 2: 100, 3: 120, 4: 235 },
      row_heights: { 0: 34 }, max_row: 40, max_col: 14,
      cells: {
        A1: makeCell('ใบเสนอราคาชุดโปรแกรม IngUn Office', undefined, { bold: true, align: 'center', bg: '#dcfce7', font_size: 16, has_border: true }),
        A2: makeCell('ลำดับ', undefined, { bold: true, align: 'center', has_border: true }),
        B2: makeCell('รายการ', undefined, { bold: true, align: 'center', has_border: true }),
        C2: makeCell('จำนวน', undefined, { bold: true, align: 'center', has_border: true }),
        D2: makeCell('ราคา', undefined, { bold: true, align: 'center', has_border: true }),
        E2: makeCell('จำนวนเงิน (คำอ่านไทย)', undefined, { bold: true, align: 'center', has_border: true }),
        A3: makeCell('1', '1', { align: 'center', has_border: true }),
        B3: makeCell('ชุดรวม 3 โปรแกรม (Kean+Kid+Kui)', undefined, { has_border: true }),
        C3: makeCell('1', '1', { align: 'right', has_border: true }),
        D3: makeCell('1090', '1,090.00', { align: 'right', num_fmt: '#,##0.00', has_border: true }),
        E3: makeCell('=BAHTTEXT(D3)', 'หนึ่งพันเก้าสิบบาทถ้วน', { bold: true, has_border: true }),
      },
    }],
  }),
};

let workbook = TEMPLATES.blank();
let activeSheetIdx = 0;
let selectedAddr = 'A1';
// Ctrl+A (Cmd+A on a Mac) selects every cell of the sheet, as in Excel: formatting and
// Delete then apply to all of them. A click or an arrow key selects one cell again.
let allSelected = false;
// The far corner of a range, as in Excel: the active cell stays where the selection
// started, and Shift+click, a drag or Shift+arrows move this corner.
let selEnd = null;
let displayCols = 18;
let displayRows = 50;
let zoomPct = 100;
let pageMargins = { top: 1.5, bottom: 1.5, left: 1.5, right: 1.5 };
let undoStack = [];
let redoStack = [];
let recents = JSON.parse(localStorage.getItem('ingun_kid_recents') || '[]');
let activeRecTab = 'recent';

function pushUndo() {
  undoStack.push(JSON.stringify(workbook));
  if (undoStack.length > 35) undoStack.shift();
  redoStack = [];
}

function undo() {
  if (!undoStack.length) return showToast('ไม่มีรายการให้เลิกทำ');
  redoStack.push(JSON.stringify(workbook));
  workbook = JSON.parse(undoStack.pop());
  renderGrid();
  showToast('เลิกทำแล้ว');
}

function redo() {
  if (!redoStack.length) return showToast('ไม่มีรายการให้ทำซ้ำ');
  undoStack.push(JSON.stringify(workbook));
  workbook = JSON.parse(redoStack.pop());
  renderGrid();
  showToast('ทำซ้ำแล้ว');
}

function saveRecent(wb) {
  const entry = {
    id: recents.find((r) => r.title === wb.title)?.id || 'wb_' + Date.now(),
    title: wb.title,
    pinned: recents.find((r) => r.title === wb.title)?.pinned || false,
    updatedAt: new Date().toISOString(),
    data: JSON.stringify(wb).length < 1_800_000 ? wb : null,
  };
  recents = [entry, ...recents.filter((r) => r.title !== wb.title)].slice(0, 16);
  try { localStorage.setItem('ingun_kid_recents', JSON.stringify(recents)); } catch {}
  renderRecents();
}

function renderRecents() {
  const list = activeRecTab === 'pinned' ? recents.filter((r) => r.pinned) : recents;
  $('#recentList').innerHTML = list.length
    ? list.map((r) => `<div class="rec-row" data-id="${r.id}"><div class="rec-left"><div class="rec-ico">X</div><div class="rec-info"><b>${escapeHtml(r.title)}</b><small>${new Date(r.updatedAt).toLocaleString('th-TH')}</small></div></div><button class="pane-close" data-pin="${r.id}">${r.pinned ? '📌' : '📍'}</button></div>`).join('')
    : `<div class="empty-rec">ยังไม่มีสมุดงานล่าสุด — กด “สมุดงานเปล่า” หรือ “เปิดจากเครื่อง” เพื่อเริ่มต้น</div>`;
  $$('[data-pin]').forEach((b) => b.addEventListener('click', (e) => {
    e.stopPropagation();
    const it = recents.find((r) => r.id === b.dataset.pin);
    if (it) { it.pinned = !it.pinned; localStorage.setItem('ingun_kid_recents', JSON.stringify(recents)); renderRecents(); }
  }));
  $$('.rec-row').forEach((row) => row.addEventListener('click', () => {
    const it = recents.find((r) => r.id === row.dataset.id);
    if (it?.data) openWorkbook(it.data);
    else openFromComputer();
  }));
}

function openWorkbook(wb) {
  workbook = JSON.parse(JSON.stringify(wb));
  activeSheetIdx = 0;
  selectedAddr = 'A1';
  selEnd = null;
  allSelected = false;
  const s = activeSheet();
  displayCols = Math.max(16, s.max_col || 16);
  displayRows = Math.max(45, s.max_row || 45);
  $('#wbTitle').value = workbook.title || 'Book1';
  $('#startScreen').hidden = true;
  $('#editorShell').hidden = false;
  buildRulers();
  renderGrid();
  recalcSheet();
  IngUnApp.path = IngUnApp.takeOpened();
  markSaved();
}

function goHome() {
  workbook.title = $('#wbTitle').value.trim() || 'Book1';
  saveRecent(workbook);
  $('#editorShell').hidden = true;
  $('#startScreen').hidden = false;
  renderRecents();
}

$$('.tpl-card').forEach((c) => c.addEventListener('click', () => openWorkbook((TEMPLATES[c.dataset.tpl] || TEMPLATES.blank)())));
$$('.snav-btn[data-snav]').forEach((b) => b.addEventListener('click', () => {
  if (b.dataset.snav === 'new') openWorkbook(TEMPLATES.blank());
  if (b.dataset.snav === 'open') openFromComputer();
}));
$$('.rectab').forEach((b) => b.addEventListener('click', () => {
  activeRecTab = b.dataset.rectab;
  $$('.rectab').forEach((x) => x.classList.toggle('active', x === b));
  renderRecents();
}));
$('#startOpenBtn').addEventListener('click', () => openFromComputer());
$('#startBtnFns').addEventListener('click', () => $('#btnShowFns').click());
$('#startBtnShortcuts').addEventListener('click', showShortcuts);
$('#btnBackHome').addEventListener('click', goHome);
$('#btnFileHome').addEventListener('click', goHome);

function activeSheet() { return workbook.sheets[activeSheetIdx]; }

// Synchronized cm Rulers (synced with zoom, scroll & page margins!)
function buildRulers() {
  const pxPerCm = 37.795 * (zoomPct / 100);
  const scrollX = $('#gridWrap')?.scrollLeft || 0;
  const scrollY = $('#gridWrap')?.scrollTop || 0;
  let h = `<div class="mshade" style="left:${44 - scrollX}px;width:${pageMargins.left * pxPerCm}px"></div>`;
  for (let mm = 0; mm <= 450; mm += 5) {
    const x = 44 + (mm / 10) * pxPerCm - scrollX;
    if (x < 0 || x > 2200) continue;
    const maj = mm % 10 === 0;
    h += `<div class="tick ${maj ? 'major' : ''}" style="left:${x}px"></div>`;
    if (maj && mm > 0) h += `<div class="rnum" style="left:${x}px">${mm / 10}</div>`;
  }
  $('#kidHRuler').innerHTML = h;

  let v = `<div class="vmshade" style="top:${23 - scrollY}px;height:${pageMargins.top * pxPerCm}px"></div>`;
  for (let mm = 0; mm <= 600; mm += 5) {
    const y = 23 + (mm / 10) * pxPerCm - scrollY;
    if (y < 0 || y > 1800) continue;
    const maj = mm % 10 === 0;
    v += `<div class="vt ${maj ? 'major' : ''}" style="top:${y}px"></div>`;
    if (maj && mm > 0) v += `<div class="vnum" style="top:${y}px">${mm / 10}</div>`;
  }
  $('#kidVRuler').innerHTML = v;
}
$('#gridWrap').addEventListener('scroll', buildRulers);
window.addEventListener('resize', buildRulers);

function buildMergeMaps(sheet) {
  const origin = new Map(), skip = new Set();
  for (const m of sheet.merges || []) {
    origin.set(`${m.start_row},${m.start_col}`, { rowspan: m.end_row - m.start_row + 1, colspan: m.end_col - m.start_col + 1 });
    for (let r = m.start_row; r <= m.end_row; r++)
      for (let c = m.start_col; c <= m.end_col; c++)
        if (!(r === m.start_row && c === m.start_col)) skip.add(`${r},${c}`);
  }
  return { origin, skip };
}

function isNumericShown(cell) {
  const v = String(cell.value ?? '').trim();
  if (!v) return false;
  return /^[-+(]?[฿$]?[\d,]*\.?\d+(E[-+]?\d+)?%?\)?$/i.test(v) || /^\d{1,2}[/-]\d{1,2}[/-]\d{2,4}$/.test(v);
}

function renderGrid() {
  const sheet = activeSheet();
  displayCols = Math.max(displayCols, sheet.max_col || 0, 14);
  displayRows = Math.max(displayRows, sheet.max_row || 0, 40);
  const { origin, skip } = buildMergeMaps(sheet);
  const scale = zoomPct / 100;

  let html = '<colgroup><col style="width:44px">';
  for (let c = 0; c < displayCols; c++) html += `<col style="width:${Math.round((sheet.col_widths?.[c] || 96) * scale)}px">`;
  html += '</colgroup><thead><tr><th class="corner"></th>';
  for (let c = 0; c < displayCols; c++) {
    html += `<th data-col-hdr="${c}">${colLetters(c)}<span class="col-resizer" data-cresize="${c}" data-tip="ลากเพื่อปรับความกว้างคอลัมน์ ${colLetters(c)}"></span></th>`;
  }
  html += '</tr></thead><tbody>';

  for (let r = 0; r < displayRows; r++) {
    const rh = Math.round((sheet.row_heights?.[r] || 24) * scale);
    html += `<tr style="height:${rh}px"><th class="row-hdr" data-row-hdr="${r}">${r + 1}<span class="row-resizer" data-rresize="${r}" data-tip="ลากเพื่อปรับความสูงแถวที่ ${r + 1}"></span></th>`;
    for (let c = 0; c < displayCols; c++) {
      const key = `${r},${c}`;
      if (skip.has(key)) continue;
      const addr = `${colLetters(c)}${r + 1}`;
      const cell = sheet.cells[addr];
      const merge = origin.get(key);
      const attrs = [`data-addr="${addr}"`, `data-r="${r}"`, `data-c="${c}"`];
      if (merge) {
        if (merge.colspan > 1) attrs.push(`colspan="${merge.colspan}"`);
        if (merge.rowspan > 1) attrs.push(`rowspan="${merge.rowspan}"`);
      }
      const cls = [];
      if (addr === selectedAddr) cls.push('selected');
      // Numbers sit on the right when no alignment is set, as in Excel.
      if (cell && !cell.align && isNumericShown(cell)) cls.push('num');
      // Errors and TRUE/FALSE sit in the middle, as in Excel's General alignment.
      else if (cell && !cell.align && /^(#(DIV\/0!|N\/A|NAME\?|NULL!|NUM!|REF!|VALUE!|CYCLE!)|TRUE|FALSE)$/.test(String(cell.value ?? ''))) cls.push('ctr');
      if (cell?.has_border) cls.push('has-border');
      if (cell?.wrap_thai) cls.push('wrap-thai');

      const st = [];
      if (cell?.bold) st.push('font-weight:700');
      if (cell?.italic) st.push('font-style:italic');
      if (cell?.bg) st.push(`background:${cell.bg}`);
      if (cell?.color) st.push(`color:${cell.color}`);
      if (cell?.align) st.push(`text-align:${cell.align === 'thai_distribute' ? 'justify' : cell.align}`);
      if (cell?.valign) st.push(`vertical-align:${cell.valign === 'center' ? 'middle' : cell.valign}`);
      if (cell?.underline) st.push('text-decoration:underline');
      if (cell?.font_size) st.push(`font-size:${cell.font_size * scale}px`);
      if (cell?.font_family) st.push(`font-family:'${cell.font_family}',sans-serif`);

      // Text runs on over empty cells to its right, as in Excel.
      let inner = cell ? escapeHtml(cell.value) : '';
      if (cell && inner && !merge && !cell.wrap_thai && (!cell.align || cell.align === 'left') && !isNumericShown(cell)) {
        const own = sheet.col_widths?.[c] || 96;
        let w = own;
        for (let cc = c + 1; cc < Math.min(displayCols, c + 16); cc++) {
          const k2 = `${r},${cc}`;
          const nb = sheet.cells[`${colLetters(cc)}${r + 1}`];
          if ((nb && String(nb.value ?? '') !== '') || skip.has(k2) || origin.has(k2)) break;
          w += sheet.col_widths?.[cc] || 96;
        }
        if (w > own) {
          cls.push('ovf');
          inner = `<span class="ov" style="width:${Math.round((w - 10) * scale)}px">${inner}</span>`;
        }
      }
      html += `<td ${attrs.join(' ')} class="${cls.join(' ')}" style="${st.join(';')}">${inner}</td>`;
    }
    html += '</tr>';
  }
  html += '</tbody>';
  $('#excelGrid').innerHTML = html;
  $('#sbDims').textContent = `${displayCols} คอลัมน์ × ${displayRows} แถว` + (sheet.merges?.length ? ` • ผสาน ${sheet.merges.length} จุด` : '');
  bindHeaderResizers();
  renderSheetTabs();
  highlightSelection();
}

// Drag a column's right edge (or a row's lower edge) to resize it, as in Excel; when
// several whole columns or rows are selected they all take the new size. Double-click
// the edge to fit the contents.
function selectedWhole(kind, idx) {
  const b = selBox();
  const whole = kind === 'col' ? (b.r1 === 0 && b.r2 >= displayRows - 1) : (b.c1 === 0 && b.c2 >= displayCols - 1);
  const [lo, hi] = kind === 'col' ? [b.c1, b.c2] : [b.r1, b.r2];
  if (whole && idx >= lo && idx <= hi) return Array.from({ length: hi - lo + 1 }, (_, i) => lo + i);
  return [idx];
}
function autoFit(kind, idx) {
  const s = activeSheet();
  const probe = document.createElement('span');
  probe.style.cssText = 'position:absolute;visibility:hidden;white-space:pre;font:inherit';
  $('#excelGrid').appendChild(probe);
  let best = kind === 'col' ? 36 : 18;
  for (const [addr, cell] of Object.entries(s.cells)) {
    const { r, c } = cellRC(addr);
    if ((kind === 'col' ? c : r) !== idx || !String(cell.value ?? '')) continue;
    // Merged cells do not count, as in Excel.
    if ((s.merges || []).some((m) => r >= m.start_row && r <= m.end_row && c >= m.start_col && c <= m.end_col && (m.end_col > m.start_col || m.end_row > m.start_row))) continue;
    probe.style.fontWeight = cell.bold ? '700' : '400';
    probe.style.fontSize = `${cell.font_size || 14}px`;
    probe.style.fontFamily = cell.font_family ? `'${cell.font_family}',sans-serif` : '';
    probe.textContent = String(cell.value);
    const rect = probe.getBoundingClientRect();
    best = Math.max(best, kind === 'col' ? Math.ceil(rect.width) + 14 : Math.ceil(rect.height) + 6);
  }
  probe.remove();
  return Math.min(kind === 'col' ? 600 : 300, best);
}
function bindHeaderResizers() {
  const bind = (kind) => $$(kind === 'col' ? '[data-cresize]' : '[data-rresize]').forEach((h) => {
    const idx = Number(kind === 'col' ? h.dataset.cresize : h.dataset.rresize);
    h.addEventListener('pointerdown', (ev) => {
      ev.preventDefault(); ev.stopPropagation();
      h.setPointerCapture?.(ev.pointerId);
      const s = activeSheet();
      const key = kind === 'col' ? 'col_widths' : 'row_heights';
      if (!s[key]) s[key] = {};
      const targets = selectedWhole(kind, idx);
      const start = kind === 'col' ? ev.clientX : ev.clientY;
      const cellEl = kind === 'col' ? h.parentElement : h.closest('tr');
      const startSize = s[key][idx] || ((kind === 'col' ? cellEl.getBoundingClientRect().width : cellEl.getBoundingClientRect().height) / (zoomPct / 100));
      let moved = false;
      pushUndo();
      const onMove = (me) => {
        const d = ((kind === 'col' ? me.clientX : me.clientY) - start) / (zoomPct / 100);
        if (Math.abs(d) < 1 && !moved) return;
        moved = true;
        const size = Math.max(kind === 'col' ? 8 : 8, Math.round(startSize + d));
        for (const t of targets) s[key][t] = size;
        // Live: change only the sizes, without drawing the grid again.
        const scale = zoomPct / 100;
        if (kind === 'col') {
          const cols = $$('#excelGrid colgroup col');
          for (const t of targets) if (cols[t + 1]) cols[t + 1].style.width = `${Math.round(size * scale)}px`;
        } else {
          for (const t of targets) { const tr = document.querySelector(`[data-row-hdr="${t}"]`)?.closest('tr'); if (tr) tr.style.height = `${Math.round(size * scale)}px`; }
        }
        placeFillHandle();
        const label = kind === 'col' ? `กว้าง: ${size} พิกเซล` : `สูง: ${size} พิกเซล`;
        $('#sbStats').textContent = label;
      };
      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        if (!moved) { undoStack.pop(); return; }
        buildRulers();
        highlightSelection();
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
    });
    h.addEventListener('dblclick', (ev) => {
      ev.preventDefault(); ev.stopPropagation();
      pushUndo();
      const s = activeSheet();
      const key = kind === 'col' ? 'col_widths' : 'row_heights';
      if (!s[key]) s[key] = {};
      for (const t of selectedWhole(kind, idx)) s[key][t] = autoFit(kind, t);
      renderGrid();
    });
  });
  bind('col');
  bind('row');
}

function renderSheetTabs() {
  $('#sheetTabs').innerHTML = workbook.sheets.map((s, i) => `<button class="stab ${i === activeSheetIdx ? 'active' : ''}" data-sidx="${i}">${escapeHtml(s.name)}</button>`).join('');
  $$('.stab').forEach((b) => b.addEventListener('click', () => {
    activeSheetIdx = Number(b.dataset.sidx);
    const s = activeSheet();
    displayCols = Math.max(14, s.max_col || 14);
    displayRows = Math.max(40, s.max_row || 40);
    selectedAddr = 'A1';
    selEnd = null;
    allSelected = false;
    renderGrid();
  }));
}

// ---- Ranges, as in Excel -------------------------------------------------------
function cellRC(addr) { return parseAddr(addr); }
function rcAddr(r, c) { return `${colLetters(c)}${r + 1}`; }
/** The selected rectangle, grown to take in any merged cell it touches. */
function selBox() {
  if (allSelected) return { r1: 0, c1: 0, r2: displayRows - 1, c2: displayCols - 1 };
  const a = cellRC(selectedAddr);
  const b = cellRC(selEnd || selectedAddr);
  const box = { r1: Math.min(a.r, b.r), c1: Math.min(a.c, b.c), r2: Math.max(a.r, b.r), c2: Math.max(a.c, b.c) };
  const merges = activeSheet().merges || [];
  let grown = true;
  while (grown) {
    grown = false;
    for (const m of merges) {
      const touches = m.start_row <= box.r2 && m.end_row >= box.r1 && m.start_col <= box.c2 && m.end_col >= box.c1;
      if (!touches) continue;
      if (m.start_row < box.r1) { box.r1 = m.start_row; grown = true; }
      if (m.end_row > box.r2) { box.r2 = m.end_row; grown = true; }
      if (m.start_col < box.c1) { box.c1 = m.start_col; grown = true; }
      if (m.end_col > box.c2) { box.c2 = m.end_col; grown = true; }
    }
  }
  return box;
}
function boxIsOneCell(box = selBox()) {
  if (box.r1 === box.r2 && box.c1 === box.c2) return true;
  return (activeSheet().merges || []).some((m) => m.start_row === box.r1 && m.start_col === box.c1 && m.end_row === box.r2 && m.end_col === box.c2);
}
function boxLabel(box = selBox()) {
  return boxIsOneCell(box) ? selectedAddr : `${rcAddr(box.r1, box.c1)}:${rcAddr(box.r2, box.c2)}`;
}
/** Calls fn(addr, r, c) for every cell of the selection (cut to the rows and columns shown). */
function forEachSelected(fn) {
  const b = selBox();
  for (let r = b.r1; r <= Math.min(b.r2, displayRows - 1); r++) for (let c = b.c1; c <= Math.min(b.c2, displayCols - 1); c++) fn(rcAddr(r, c), r, c);
}
function selectCell(addr, extend = false) {
  allSelected = false;
  if (extend) selEnd = addr;
  else { selectedAddr = addr; selEnd = null; }
  highlightSelection();
}
function activeCell() { return activeSheet().cells[selectedAddr]; }

// Formulas keep pointing at the right cells when copied, filled or when rows and
// columns are inserted or deleted, as in Excel. `$` keeps a row or column fixed.
function mapRefs(formula, fn) {
  if (!String(formula).startsWith('=')) return formula;
  // Leave "text" and 'sheet names' as they are.
  const parts = String(formula).split(/("(?:[^"]|"")*"|'(?:[^']|'')*')/);
  return parts.map((part, i) => {
    if (i % 2 === 1) return part;
    return part.replace(/(^|[^A-Za-z0-9_.$\u0E00-\u0E7F])(\$?)([A-Za-z]{1,3})(\$?)(\d+)(?![A-Za-z0-9_(])/g, (m, pre, ca, col, ra, row) => {
      let c = 0;
      for (const ch of col.toUpperCase()) c = c * 26 + (ch.charCodeAt(0) - 64);
      const out = fn({ r: Number(row) - 1, c: c - 1, rowAbs: !!ra, colAbs: !!ca });
      if (!out) return `${pre}#REF!`;
      return `${pre}${ca}${colLetters(out.c)}${ra}${out.r + 1}`;
    });
  }).join('');
}
function shiftFormula(formula, dr, dc) {
  return mapRefs(formula, (ref) => {
    const r = ref.rowAbs ? ref.r : ref.r + dr;
    const c = ref.colAbs ? ref.c : ref.c + dc;
    return r < 0 || c < 0 ? null : { r, c };
  });
}

function rangeStats() {
  const box = selBox();
  if (boxIsOneCell(box)) return null;
  let sum = 0, nums = 0, count = 0;
  const cells = activeSheet().cells;
  for (const [addr, cell] of Object.entries(cells)) {
    const { r, c } = cellRC(addr);
    if (r < box.r1 || r > box.r2 || c < box.c1 || c > box.c2) continue;
    if (cell.value === '' || cell.value == null) continue;
    count++;
    const n = Number(String(cell.raw ?? '').startsWith('=') ? String(cell.value).replace(/,/g, '') : String(cell.raw).replace(/,/g, ''));
    if (String(cell.value).trim() !== '' && !isNaN(n)) { sum += n; nums++; }
  }
  return { sum, nums, count };
}

function highlightSelection() {
  $('#excelGrid').classList.toggle('all-selected', allSelected);
  $$('#excelGrid td.selected, #excelGrid td.in-range').forEach((td) => td.classList.remove('selected', 'in-range'));
  $$('#excelGrid th.active-hdr, #excelGrid th.sel-hdr').forEach((th) => th.classList.remove('active-hdr', 'sel-hdr'));
  const box = selBox();
  const many = !boxIsOneCell(box);
  if (many) {
    $$('#excelGrid td[data-addr]').forEach((x) => {
      const r = Number(x.dataset.r), c = Number(x.dataset.c);
      if (r >= box.r1 && r <= box.r2 && c >= box.c1 && c <= box.c2) x.classList.add('in-range');
    });
  }
  for (let r = box.r1; r <= Math.min(box.r2, displayRows - 1); r++) document.querySelector(`[data-row-hdr="${r}"]`)?.classList.add('active-hdr');
  for (let c = box.c1; c <= Math.min(box.c2, displayCols - 1); c++) document.querySelector(`[data-col-hdr="${c}"]`)?.classList.add('active-hdr');
  if (box.r1 === 0 && box.r2 >= displayRows - 1) for (let c = box.c1; c <= box.c2; c++) document.querySelector(`[data-col-hdr="${c}"]`)?.classList.add('sel-hdr');
  if (box.c1 === 0 && box.c2 >= displayCols - 1) for (let r = box.r1; r <= box.r2; r++) document.querySelector(`[data-row-hdr="${r}"]`)?.classList.add('sel-hdr');
  const td = document.querySelector(`#excelGrid td[data-addr="${selectedAddr}"]`);
  if (td) td.classList.add('selected');
  placeFillHandle();
  $('#nameBox').value = boxLabel(box);
  const cell = activeSheet().cells[selectedAddr];
  $('#formulaInput').value = cell ? cell.raw : '';
  $('#btnBold').classList.toggle('active', !!cell?.bold);
  $('#btnItalic').classList.toggle('active', !!cell?.italic);
  $('#btnBorder').classList.toggle('active', !!cell?.has_border);
  $('#btnWrapThai').classList.toggle('active', !!cell?.wrap_thai);
  // The boxes show this cell's own font, or the sheet's default, never the previous
  // cell's: a value left over from another cell would be applied by mistake.
  $('#cellFontSize').value = cell?.font_size || 14;
  if (window.IngUnSharedFonts?.pick) IngUnSharedFonts.pick($('#cellFont'), cell?.font_family);
  else $('#cellFont').value = cell?.font_family || $('#cellFont').options[0]?.value || '';
  const num = cell ? parseFloat(String(cell.value).replace(/,/g, '')) : NaN;
  const st = rangeStats();
  const fmt = (n) => n.toLocaleString('th-TH', { maximumFractionDigits: 6 });
  $('#sbStats').textContent = st
    ? (st.nums ? `ค่าเฉลี่ย: ${fmt(st.sum / st.nums)}   จำนวน: ${st.count}   ผลรวม: ${fmt(st.sum)}` : `จำนวน: ${st.count}`)
    : (!isNaN(num) ? `ค่า: ${num.toLocaleString('th-TH', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}` : (cell?.value ? `${cell.value.length} ตัวอักษร` : 'เซลล์ว่าง'));
}

// Every sheet is worked out together, so formulas can refer to other sheets, and each
// cell is shown in its number format (src-tauri: kid_recalculate_book).
let recalcBusy = null;
async function recalcSheet() {
  if (!invoke) { renderGrid(); return; }
  const run = async () => {
    const sheets = workbook.sheets.map((sh) => {
      const cells = {}, formats = {};
      for (const [k, v] of Object.entries(sh.cells || {})) {
        cells[k] = String(v.raw ?? '');
        if (v.num_fmt) formats[k] = v.num_fmt;
      }
      return { name: sh.name, cells, formats };
    });
    const out = await invoke('kid_recalculate_book', { sheets });
    out.forEach((vals, i) => {
      const sh = workbook.sheets[i];
      for (const [k, val] of Object.entries(vals)) if (sh.cells[k]) sh.cells[k].value = val;
    });
  };
  try {
    recalcBusy = (recalcBusy || Promise.resolve()).then(run, run);
    await recalcBusy;
  } catch (e) { showToast(`คำนวณสูตรไม่สำเร็จ: ${e}`); }
  renderGrid();
}

function setCellValue(addr, rawText) {
  pushUndo();
  const sheet = activeSheet();
  if (!sheet.cells[addr]) sheet.cells[addr] = makeCell(rawText, rawText);
  else { sheet.cells[addr].raw = rawText; sheet.cells[addr].value = rawText; }
  // As in Excel, typing 1,234 keeps showing the comma (format #,##0).
  if (/^-?\d{1,3}(,\d{3})+$/.test(String(rawText).trim()) && !sheet.cells[addr].num_fmt) sheet.cells[addr].num_fmt = '#,##0';
  // A formula that gives a date or time shows as one, as Excel sets the format itself.
  const fn = /^=\s*([A-Z.]+)\(/i.exec(String(rawText))?.[1]?.toUpperCase();
  const autoFmt = { DATE: 'd/m/yyyy', TODAY: 'd/m/yyyy', EDATE: 'd/m/yyyy', EOMONTH: 'd/m/yyyy', DATEVALUE: 'd/m/yyyy', WORKDAY: 'd/m/yyyy', NOW: 'd/m/yyyy h:mm', TIME: 'h:mm AM/PM', TIMEVALUE: 'h:mm AM/PM' }[fn];
  if (autoFmt && !sheet.cells[addr].num_fmt) sheet.cells[addr].num_fmt = autoFmt;
  if ($('#chkAutoSave').checked) saveRecent(workbook);
  // Other formulas may use this cell, so the sheet is worked out again.
  recalcSheet();
}

/** Works out the formulas again (number formats too) and redraws. */
function afterChange() {
  if ($('#chkAutoSave').checked) saveRecent(workbook);
  if (invoke) recalcSheet();
  else renderGrid();
}

function mutateCell(fn) {
  pushUndo();
  const s = activeSheet();
  if (allSelected) {
    // Every cell that has something in it (empty cells take the format when typed into).
    Object.values(s.cells).forEach(fn);
    afterChange();
    return;
  }
  // Every cell of the selection, empty ones too, as Excel formats a range.
  forEachSelected((addr) => {
    if (!s.cells[addr]) s.cells[addr] = makeCell('');
    fn(s.cells[addr]);
  });
  afterChange();
  return;
  renderGrid();
}

// Grid events
// Click selects a cell, a drag or Shift+click selects a range, and a click on a column
// letter or row number selects the whole column or row (a drag along them, several).
let dragSel = null;
$('#excelGrid').addEventListener('pointerdown', (e) => {
  if (e.button > 0) return;
  if (e.target.closest('.col-resizer, .row-resizer')) return;
  const td = e.target.closest('td[data-addr]');
  const colH = e.target.closest('th[data-col-hdr]');
  const rowH = e.target.closest('th[data-row-hdr]');
  const corner = e.target.closest('th.corner');
  if (td && td.isContentEditable) return;
  if (corner) { allSelected = true; selEnd = null; highlightSelection(); return; }
  if (colH) {
    const c = Number(colH.dataset.colHdr);
    if (!e.shiftKey) { selectedAddr = rcAddr(0, c); }
    allSelected = false;
    selEnd = rcAddr(displayRows - 1, c);
    if (e.shiftKey) { const a = cellRC(selectedAddr); selectedAddr = rcAddr(0, a.c); }
    dragSel = { kind: 'col' };
  } else if (rowH) {
    const r = Number(rowH.dataset.rowHdr);
    if (!e.shiftKey) { selectedAddr = rcAddr(r, 0); }
    allSelected = false;
    selEnd = rcAddr(r, displayCols - 1);
    if (e.shiftKey) { const a = cellRC(selectedAddr); selectedAddr = rcAddr(a.r, 0); }
    dragSel = { kind: 'row' };
  } else if (td) {
    // A finger moving on the sheet scrolls it; only a mouse or pen drags a range.
    if (e.pointerType === 'touch') { selectCell(td.dataset.addr, e.shiftKey); return; }
    e.preventDefault();
    selectCell(td.dataset.addr, e.shiftKey);
    dragSel = { kind: 'cell' };
  } else return;
  highlightSelection();
  $('#gridWrap').focus({ preventScroll: true });
});
window.addEventListener('pointermove', (e) => {
  if (!dragSel || !(e.buttons & 1)) return;
  const el = document.elementFromPoint(e.clientX, e.clientY);
  if (!el) return;
  if (dragSel.kind === 'cell') {
    const td = el.closest?.('#excelGrid td[data-addr]');
    if (td && td.dataset.addr !== selEnd) { selEnd = td.dataset.addr; highlightSelection(); }
  } else if (dragSel.kind === 'col') {
    const th = el.closest?.('#excelGrid th[data-col-hdr], #excelGrid td[data-addr]');
    if (th) { const c = Number(th.dataset.colHdr ?? th.dataset.c); selEnd = rcAddr(displayRows - 1, c); highlightSelection(); }
  } else {
    const th = el.closest?.('#excelGrid th[data-row-hdr], #excelGrid td[data-addr]');
    if (th) { const r = Number(th.dataset.rowHdr ?? th.dataset.r); selEnd = rcAddr(r, displayCols - 1); highlightSelection(); }
  }
});
window.addEventListener('pointerup', () => { dragSel = null; });
// Moves the selected cell, as the arrow, Enter and Tab keys do in Excel.
// With Shift the far corner of the range moves instead (Shift+arrows); with Ctrl the
// move goes to the edge of the data, as in Excel.
function moveSelection(dir, extend = false, jump = false) {
  const from = cellRC(extend ? (selEnd || selectedAddr) : selectedAddr);
  // Step over a merged cell as one cell.
  const m = (activeSheet().merges || []).find((x) => from.r >= x.start_row && from.r <= x.end_row && from.c >= x.start_col && from.c <= x.end_col);
  let { r, c } = from;
  if (m && !extend) {
    if (dir === 'down') r = m.end_row;
    if (dir === 'right') c = m.end_col;
    if (dir === 'up') r = m.start_row;
    if (dir === 'left') c = m.start_col;
  }
  const dr = dir === 'down' ? 1 : dir === 'up' ? -1 : 0;
  const dc = dir === 'right' ? 1 : dir === 'left' ? -1 : 0;
  if (jump) {
    const filled = (rr, cc) => { const x = activeSheet().cells[rcAddr(rr, cc)]; return !!x && String(x.raw ?? '') !== ''; };
    const inside = (rr, cc) => rr >= 0 && cc >= 0 && rr < displayRows && cc < displayCols;
    if (filled(r, c) && inside(r + dr, c + dc) && filled(r + dr, c + dc)) {
      while (inside(r + dr, c + dc) && filled(r + dr, c + dc)) { r += dr; c += dc; }
    } else {
      r += dr; c += dc;
      while (inside(r, c) && !filled(r, c) && inside(r + dr, c + dc)) { r += dr; c += dc; }
    }
  } else { r += dr; c += dc; }
  r = Math.max(0, Math.min(displayRows - 1, r));
  c = Math.max(0, Math.min(displayCols - 1, c));
  allSelected = false;
  if (extend) selEnd = rcAddr(r, c);
  else { selectedAddr = rcAddr(r, c); selEnd = null; }
  highlightSelection();
  document.querySelector(`#excelGrid td[data-addr="${extend ? selEnd : selectedAddr}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

// Editing a cell, as in Excel: typing on a selected cell replaces what is in it,
// double click or F2 edits it; Enter keeps the entry and moves down (Shift+Enter up),
// Tab moves right (Shift+Tab left), Esc leaves the cell as it was, Alt+Enter starts a
// new line inside the cell.
function startInlineEdit(td, typed) {
  if (!td || td.isContentEditable) return;
  const addr = td.dataset.addr;
  const before = activeSheet().cells[addr]?.raw || '';
  td.contentEditable = 'true';
  td.textContent = typed != null ? typed : before;
  td.focus();
  const caret = document.createRange();
  caret.selectNodeContents(td);
  caret.collapse(false);
  const sel = window.getSelection();
  sel.removeAllRanges();
  sel.addRange(caret);
  let finished = false;
  const onKey = (ke) => {
    if (ke.isComposing) return;
    // Keys used here are not also taken by the sheet's own navigation.
    if (ke.key === 'Enter' || ke.key === 'Tab' || ke.key === 'Escape') ke.stopPropagation();
    if (ke.key === 'Enter' && ke.altKey) {
      ke.preventDefault();
      document.execCommand('insertLineBreak');
    } else if (ke.key === 'Enter') {
      ke.preventDefault();
      finish(true, ke.shiftKey ? 'up' : 'down');
    } else if (ke.key === 'Tab') {
      ke.preventDefault();
      finish(true, ke.shiftKey ? 'left' : 'right');
    } else if (ke.key === 'Escape') {
      ke.preventDefault();
      ke.stopPropagation();
      finish(false);
    }
  };
  const finish = (save, move) => {
    if (finished) return;
    finished = true;
    td.removeEventListener('keydown', onKey);
    td.contentEditable = 'false';
    const text = (td.innerText || '').replace(/\n$/, '');
    if (save && text !== before) setCellValue(addr, text);
    else renderGrid();
    if (move) moveSelection(move);
  };
  td.addEventListener('blur', () => finish(true), { once: true });
  td.addEventListener('keydown', onKey);
}
$('#excelGrid').addEventListener('dblclick', (e) => startInlineEdit(e.target.closest('td')));
$('#btnApplyFormula').addEventListener('click', () => setCellValue(selectedAddr, $('#formulaInput').value));
$('#formulaInput').addEventListener('keydown', (e) => { if (e.key === 'Enter') setCellValue(selectedAddr, $('#formulaInput').value); });

// Ribbon controls
$$('.rtab').forEach((b) => b.addEventListener('click', () => {
  $$('.rtab').forEach((x) => x.classList.toggle('active', x === b));
  $$('.rpanel').forEach((p) => p.classList.toggle('active', p.dataset.panel === b.dataset.tab));
}));

$('#cellFont').addEventListener('change', (e) => mutateCell((c) => (c.font_family = e.target.value)));
$('#cellFontSize').addEventListener('change', (e) => mutateCell((c) => (c.font_size = Number(e.target.value) || 14)));
$('#btnFontUp').addEventListener('click', () => mutateCell((c) => (c.font_size = (c.font_size || 14) + 1)));
$('#btnFontDown').addEventListener('click', () => mutateCell((c) => (c.font_size = Math.max(8, (c.font_size || 14) - 1))));
$('#btnBold').addEventListener('click', () => { const v = !activeCell()?.bold; mutateCell((c) => (c.bold = v)); });
$('#btnItalic').addEventListener('click', () => { const v = !activeCell()?.italic; mutateCell((c) => (c.italic = v)); });
$('#btnBorder').addEventListener('click', () => { const v = !activeCell()?.has_border; mutateCell((c) => (c.has_border = v)); });
$('#btnWrapThai').addEventListener('click', () => { const v = !activeCell()?.wrap_thai; mutateCell((c) => (c.wrap_thai = v)); });
$('#cellBg').addEventListener('input', (e) => mutateCell((c) => (c.bg = e.target.value)));
$('#cellColor').addEventListener('input', (e) => mutateCell((c) => (c.color = e.target.value)));
// The broom clears everything (Excel's Clear All); the Delete key clears what is in
// the cells and keeps their formatting (Excel's Clear Contents).
$('#btnClearCell').addEventListener('click', () => {
  pushUndo();
  if (allSelected) activeSheet().cells = {};
  else forEachSelected((addr) => delete activeSheet().cells[addr]);
  afterChange();
});
function clearContents() {
  pushUndo();
  const s = activeSheet();
  const wipe = (addr) => {
    const c = s.cells[addr];
    if (!c) return;
    c.raw = ''; c.value = '';
    const styled = c.bold || c.italic || c.bg || c.color || c.align || c.valign || c.has_border || c.num_fmt || c.font_size || c.font_family || c.wrap_thai;
    if (!styled) delete s.cells[addr];
  };
  if (allSelected) Object.keys(s.cells).forEach(wipe);
  else forEachSelected(wipe);
  afterChange();
}
$$('[data-align]').forEach((b) => b.addEventListener('click', () => mutateCell((c) => (c.align = b.dataset.align))));

// Merge & Center, Merge Across, Merge Cells and Unmerge Cells, as in Excel. Merging
// keeps only the upper-left value, so Kid asks first when other cells have data.
async function mergeSelection(mode) {
  const box = selBox();
  const s = activeSheet();
  if (!s.merges) s.merges = [];
  const exact = s.merges.find((m) => m.start_row === box.r1 && m.start_col === box.c1 && m.end_row === box.r2 && m.end_col === box.c2);
  if (mode === 'unmerge' || (mode === 'center' && exact)) {
    pushUndo();
    s.merges = s.merges.filter((m) => !(m.start_row <= box.r2 && m.end_row >= box.r1 && m.start_col <= box.c2 && m.end_col >= box.c1));
    afterChange();
    showToast('ยกเลิกการผสานเซลล์แล้ว');
    return;
  }
  if (box.r1 === box.r2 && box.c1 === box.c2) return showToast('ลากเลือกหลายเซลล์ก่อน แล้วจึงผสาน');
  if (mode === 'across' && box.c1 === box.c2) return showToast('ผสานตามแถวต้องเลือกมากกว่าหนึ่งคอลัมน์');
  // Values that would be lost.
  const keepers = mode === 'across' ? Array.from({ length: box.r2 - box.r1 + 1 }, (_, i) => rcAddr(box.r1 + i, box.c1)) : [rcAddr(box.r1, box.c1)];
  let lost = 0;
  for (let r = box.r1; r <= box.r2; r++) for (let c = box.c1; c <= box.c2; c++) {
    const addr = rcAddr(r, c);
    if (!keepers.includes(addr) && String(s.cells[addr]?.raw ?? '') !== '') lost++;
  }
  if (lost) {
    const ok = await IngUnApp.confirm('ผสานเซลล์', 'การผสานเซลล์จะเก็บเฉพาะค่าที่อยู่ซ้ายบนสุด ค่าอื่นจะหายไป', 'ผสานเซลล์');
    if (!ok) return;
  }
  pushUndo();
  s.merges = s.merges.filter((m) => !(m.start_row <= box.r2 && m.end_row >= box.r1 && m.start_col <= box.c2 && m.end_col >= box.c1));
  const rows = mode === 'across' ? Array.from({ length: box.r2 - box.r1 + 1 }, (_, i) => [box.r1 + i, box.r1 + i]) : [[box.r1, box.r2]];
  for (const [r1, r2] of rows) {
    s.merges.push({ start_row: r1, start_col: box.c1, end_row: r2, end_col: box.c2 });
    for (let r = r1; r <= r2; r++) for (let c = box.c1; c <= box.c2; c++) {
      if (r === r1 && c === box.c1) continue;
      const cell = s.cells[rcAddr(r, c)];
      if (cell) { cell.raw = ''; cell.value = ''; }
    }
    const top = rcAddr(r1, box.c1);
    if (mode === 'center') {
      if (!s.cells[top]) s.cells[top] = makeCell('');
      s.cells[top].align = 'center';
    }
  }
  selectedAddr = rcAddr(box.r1, box.c1);
  selEnd = null;
  afterChange();
  showToast(mode === 'center' ? 'ผสานและจัดกึ่งกลางแล้ว' : mode === 'across' ? 'ผสานตามแถวแล้ว' : 'ผสานเซลล์แล้ว');
}
$('#btnMergeCenter').addEventListener('click', () => mergeSelection('center'));
$('#btnMergeAcross').addEventListener('click', () => mergeSelection('across'));
$('#btnMergeCells').addEventListener('click', () => mergeSelection('cells'));
$('#btnUnmerge').addEventListener('click', () => mergeSelection('unmerge'));
$('#btnMergeMenu').addEventListener('click', (e) => {
  e.stopPropagation();
  const m = $('#mergeMenu');
  m.hidden = !m.hidden;
  if (!m.hidden) {
    const r = $('#btnMergeCenter').getBoundingClientRect();
    m.style.left = `${r.left}px`;
    m.style.top = `${r.bottom + 4}px`;
  }
});
$('#mergeMenu').addEventListener('click', () => ($('#mergeMenu').hidden = true));
window.addEventListener('pointerdown', (e) => { if (!e.target.closest('#mergeMenu, #btnMergeMenu')) $('#mergeMenu').hidden = true; }, true);
$$('[data-valign]').forEach((b) => b.addEventListener('click', () => mutateCell((c) => (c.valign = b.dataset.valign))));

// Number formats are Excel format codes; the formula engine shows each number in its
// cell's format, so the value itself never changes.
$('#btnFmtComma').addEventListener('click', () => mutateCell((c) => (c.num_fmt = '#,##0.00')));
$('#btnFmtInt').addEventListener('click', () => mutateCell((c) => (c.num_fmt = '#,##0')));
$('#btnFmtPct').addEventListener('click', () => mutateCell((c) => (c.num_fmt = '0%')));
function changeDecimals(delta) {
  const base = activeCell()?.num_fmt || '0';
  const m = /^(.*?0)(\.(0+))?(%?)$/.exec(base.split(';')[0]);
  let fmt;
  if (m) {
    const d = Math.max(0, (m[3] || '').length + delta);
    fmt = `${m[1]}${d ? `.${'0'.repeat(d)}` : ''}${m[4]}`;
  } else fmt = delta > 0 ? '0.0' : '0';
  mutateCell((c) => (c.num_fmt = fmt));
}
$('#btnDecMore').addEventListener('click', () => changeDecimals(1));
$('#btnDecLess').addEventListener('click', () => changeDecimals(-1));
$('#btnFmtGeneral').addEventListener('click', () => mutateCell((c) => (c.num_fmt = null)));
$('#btnFmtBaht').addEventListener('click', () => {
  const { r, c } = parseAddr(selectedAddr);
  const src = c > 0 ? `${colLetters(c - 1)}${r + 1}` : selectedAddr;
  setCellValue(selectedAddr, `=BAHTTEXT(${src})`);
});
// AutoSum as in Excel: with numbers selected, the total goes under them; otherwise it
// adds up the numbers directly above (or to the left of) the cell.
$('#btnAutoSum').addEventListener('click', () => {
  const s = activeSheet();
  const box = selBox();
  const isNum = (r, c) => { const x = s.cells[rcAddr(r, c)]; return x && x.raw !== '' && !isNaN(Number(String(x.raw).replace(/,/g, ''))) || (x && String(x.raw).startsWith('=')); };
  if (!boxIsOneCell(box)) {
    pushUndo();
    for (let c = box.c1; c <= box.c2; c++) {
      const col = colLetters(c);
      const target = rcAddr(box.r2 + 1, c);
      if (!s.cells[target]) s.cells[target] = makeCell('');
      s.cells[target].raw = `=SUM(${col}${box.r1 + 1}:${col}${box.r2 + 1})`;
    }
    afterChange();
    return;
  }
  const { r, c } = cellRC(selectedAddr);
  let top = r - 1;
  while (top >= 0 && isNum(top, c)) top--;
  if (top < r - 1) return setCellValue(selectedAddr, `=SUM(${colLetters(c)}${top + 2}:${colLetters(c)}${r})`);
  let left = c - 1;
  while (left >= 0 && isNum(r, left)) left--;
  if (left < c - 1) return setCellValue(selectedAddr, `=SUM(${colLetters(left + 1)}${r + 1}:${colLetters(c - 1)}${r + 1})`);
  setCellValue(selectedAddr, r >= 1 ? `=SUM(${colLetters(c)}1:${colLetters(c)}${r})` : '=SUM()');
});
$$('[data-fn]').forEach((b) => b.addEventListener('click', () => {
  const fn = b.dataset.fn;
  const { r, c } = parseAddr(selectedAddr);
  const col = colLetters(c);
  if (fn === 'BAHTTEXT') setCellValue(selectedAddr, `=BAHTTEXT(${c > 0 ? colLetters(c - 1) : col}${r + 1})`);
  else setCellValue(selectedAddr, `=${fn}(${col}1:${col}${Math.max(1, r)})`);
}));

// Inserting or deleting rows and columns moves the cells, their sizes and merged
// cells, and formulas everywhere in the workbook keep pointing at the same data; a
// formula whose cell was deleted shows #REF!, as in Excel.
function shiftSheet(kind, at, count) {
  // kind: 'row' or 'col'; count > 0 inserts before `at`, count < 0 deletes -count from `at`.
  const sheetName = activeSheet().name;
  const moveIdx = (i) => {
    if (count > 0) return i >= at ? i + count : i;
    const n = -count;
    if (i >= at && i < at + n) return null;
    return i >= at + n ? i - n : i;
  };
  // 1. Formulas in every sheet that refer to this sheet.
  workbook.sheets.forEach((sh, si) => {
    for (const cell of Object.values(sh.cells)) {
      if (!String(cell.raw ?? '').startsWith('=')) continue;
      cell.raw = mapRefsFor(cell.raw, si === activeSheetIdx, sheetName, (ref) => {
        const r = kind === 'row' ? moveIdx(ref.r) : ref.r;
        const c = kind === 'col' ? moveIdx(ref.c) : ref.c;
        return r == null || c == null ? null : { r, c };
      });
    }
  });
  const s = activeSheet();
  // 2. The cells themselves.
  const next = {};
  for (const [addr, cell] of Object.entries(s.cells)) {
    const p = cellRC(addr);
    const r = kind === 'row' ? moveIdx(p.r) : p.r;
    const c = kind === 'col' ? moveIdx(p.c) : p.c;
    if (r == null || c == null) continue;
    next[rcAddr(r, c)] = cell;
  }
  s.cells = next;
  // 3. Sizes.
  const sizes = kind === 'row' ? 'row_heights' : 'col_widths';
  const ns = {};
  for (const [k, v] of Object.entries(s[sizes] || {})) { const i = moveIdx(Number(k)); if (i != null) ns[i] = v; }
  s[sizes] = ns;
  // 4. Merged cells.
  s.merges = (s.merges || []).map((m) => {
    const [a0, a1] = kind === 'row' ? ['start_row', 'end_row'] : ['start_col', 'end_col'];
    let st = m[a0], en = m[a1];
    if (count > 0) { if (st >= at) st += count; if (en >= at) en += count; }
    else {
      const n = -count;
      const keep = (i) => (i < at ? i : i >= at + n ? i - n : null);
      const ns2 = keep(st) ?? at; const ne = keep(en) ?? at - 1;
      if (ne < ns2) return null;
      st = ns2; en = ne;
    }
    return { ...m, [a0]: st, [a1]: en };
  }).filter((m) => m && (m.end_row > m.start_row || m.end_col > m.start_col));
  if (kind === 'row') { displayRows = Math.max(1, displayRows + count); s.max_row = Math.max(0, (s.max_row || 0) + count); }
  else { displayCols = Math.max(1, displayCols + count); s.max_col = Math.max(0, (s.max_col || 0) + count); }
}
/** Like mapRefs, but only references to `sheetName` (or unqualified ones in that sheet). */
function mapRefsFor(formula, sameSheet, sheetName, fn) {
  const parts = String(formula).split(/("(?:[^"]|"")*")/);
  return parts.map((part, i) => {
    if (i % 2 === 1) return part;
    return part.replace(/((?:'(?:[^']|'')+'|[A-Za-z0-9_\u0E00-\u0E7F.]+)!)?(\$?)([A-Za-z]{1,3})(\$?)(\d+)(?![A-Za-z0-9_(])/g, (m, sheet, ca, col, ra, row, offset, whole) => {
      const before = whole[offset - 1];
      if (!sheet && before && /[A-Za-z0-9_.$\u0E00-\u0E7F]/.test(before)) return m;
      const target = sheet ? sheet.slice(0, -1).replace(/^'|'$/g, '').replace(/''/g, "'") : null;
      const mine = target ? target === sheetName : sameSheet;
      if (!mine) return m;
      let c = 0;
      for (const ch of col.toUpperCase()) c = c * 26 + (ch.charCodeAt(0) - 64);
      const out = fn({ r: Number(row) - 1, c: c - 1 });
      if (!out) return `${sheet || ''}#REF!`;
      return `${sheet || ''}${ca}${colLetters(out.c)}${ra}${out.r + 1}`;
    });
  }).join('');
}
function insertRows() {
  const b = selBox();
  pushUndo();
  shiftSheet('row', b.r1, b.r2 - b.r1 + 1);
  afterChange();
  showToast(`แทรก ${b.r2 - b.r1 + 1} แถวแล้ว`);
}
function insertCols() {
  const b = selBox();
  pushUndo();
  shiftSheet('col', b.c1, b.c2 - b.c1 + 1);
  afterChange();
  showToast(`แทรก ${b.c2 - b.c1 + 1} คอลัมน์แล้ว`);
}
function deleteRows() {
  const b = selBox();
  pushUndo();
  shiftSheet('row', b.r1, -(b.r2 - b.r1 + 1));
  selEnd = null;
  afterChange();
  showToast(`ลบ ${b.r2 - b.r1 + 1} แถวแล้ว`);
}
function deleteCols() {
  const b = selBox();
  pushUndo();
  shiftSheet('col', b.c1, -(b.c2 - b.c1 + 1));
  selEnd = null;
  afterChange();
  showToast(`ลบ ${b.c2 - b.c1 + 1} คอลัมน์แล้ว`);
}
$('#btnInsRowAbove').addEventListener('click', insertRows);
$('#btnInsColLeft')?.addEventListener('click', insertCols);
$('#btnDelRow')?.addEventListener('click', deleteRows);
$('#btnDelCol')?.addEventListener('click', deleteCols);

// ---- Fill handle, copy and paste, as in Excel ------------------------------------
// The small square at the bottom-right of the selection copies it down or across when
// dragged: formulas move with the cells, a run of numbers carries on (1, 2 → 3, 4...),
// and text ending in a number counts up (ข้อ 1 → ข้อ 2).
const fillHandle = document.createElement('div');
fillHandle.className = 'fill-handle';
fillHandle.title = 'ลากเพื่อคัดลอกหรือเติมลำดับต่อ';
$('#gridWrap').appendChild(fillHandle);
function placeFillHandle() {
  const fillHandle = document.querySelector('.fill-handle');
  if (!fillHandle) return;
  const box = selBox();
  const last = document.querySelector(`#excelGrid td[data-addr="${rcAddr(Math.min(box.r2, displayRows - 1), Math.min(box.c2, displayCols - 1))}"]`)
    || document.querySelector(`#excelGrid td[data-addr="${rcAddr(box.r1, box.c1)}"]`);
  if (!last || allSelected) { fillHandle.hidden = true; return; }
  const wrap = $('#gridWrap');
  const wr = wrap.getBoundingClientRect();
  const r = last.getBoundingClientRect();
  fillHandle.hidden = false;
  fillHandle.style.left = `${r.right - wr.left + wrap.scrollLeft - 4}px`;
  fillHandle.style.top = `${r.bottom - wr.top + wrap.scrollTop - 4}px`;
}
$('#gridWrap').addEventListener('scroll', placeFillHandle, { passive: true });

function copyCell(cell) { return cell ? JSON.parse(JSON.stringify(cell)) : null; }
/** The value a source cell gives at `step` cells along a fill (series or copy). */
function seriesFill(sources, step) {
  // sources: the cells along the fill direction (one row or column of the selection).
  const nums = sources.map((c) => (c && c.raw !== '' && !String(c.raw).startsWith('=') ? Number(String(c.raw).replace(/,/g, '')) : NaN));
  if (sources.length >= 2 && nums.every((n) => !isNaN(n))) {
    // A straight line through the values (Excel's linear trend).
    const n = nums.length;
    const xs = nums.map((_, i) => i);
    const mx = xs.reduce((a, b) => a + b) / n, my = nums.reduce((a, b) => a + b) / n;
    const slope = xs.reduce((a, x, i) => a + (x - mx) * (nums[i] - my), 0) / xs.reduce((a, x) => a + (x - mx) ** 2, 0);
    const v = my + slope * (n - 1 + step - mx);
    return { raw: String(Math.round(v * 1e10) / 1e10) };
  }
  const src = sources[(step - 1) % sources.length];
  if (!src) return null;
  const m = sources.length === 1 && !String(src.raw).startsWith('=') ? /^(.*?)(\d+)$/.exec(String(src.raw)) : null;
  if (m && isNaN(Number(src.raw))) return { raw: `${m[1]}${Number(m[2]) + step}` };
  return null; // copy
}
function fillTo(dir, count) {
  const box = selBox();
  const s = activeSheet();
  pushUndo();
  const h = box.r2 - box.r1 + 1, w = box.c2 - box.c1 + 1;
  if (dir === 'down' || dir === 'up') {
    for (let c = box.c1; c <= box.c2; c++) {
      const col = [];
      for (let r = box.r1; r <= box.r2; r++) col.push(s.cells[rcAddr(r, c)]);
      const ordered = dir === 'down' ? col : [...col].reverse();
      for (let k = 1; k <= count; k++) {
        const r = dir === 'down' ? box.r2 + k : box.r1 - k;
        if (r < 0) break;
        const srcIdx = (k - 1) % h;
        const srcR = dir === 'down' ? box.r1 + srcIdx : box.r2 - srcIdx;
        const src = s.cells[rcAddr(srcR, c)];
        const ser = seriesFill(ordered, k);
        const cell = copyCell(src) || makeCell('');
        if (ser) cell.raw = ser.raw;
        else if (src && String(src.raw).startsWith('=')) cell.raw = shiftFormula(src.raw, r - srcR, 0);
        if (!src && !ser) delete s.cells[rcAddr(r, c)];
        else s.cells[rcAddr(r, c)] = cell;
      }
    }
    if (dir === 'down') selEnd = rcAddr(box.r2 + count, box.c2);
    else { selectedAddr = rcAddr(Math.max(0, box.r1 - count), box.c1); selEnd = rcAddr(box.r2, box.c2); }
  } else {
    for (let r = box.r1; r <= box.r2; r++) {
      const row = [];
      for (let c = box.c1; c <= box.c2; c++) row.push(s.cells[rcAddr(r, c)]);
      const ordered = dir === 'right' ? row : [...row].reverse();
      for (let k = 1; k <= count; k++) {
        const c = dir === 'right' ? box.c2 + k : box.c1 - k;
        if (c < 0) break;
        const srcIdx = (k - 1) % w;
        const srcC = dir === 'right' ? box.c1 + srcIdx : box.c2 - srcIdx;
        const src = s.cells[rcAddr(r, srcC)];
        const ser = seriesFill(ordered, k);
        const cell = copyCell(src) || makeCell('');
        if (ser) cell.raw = ser.raw;
        else if (src && String(src.raw).startsWith('=')) cell.raw = shiftFormula(src.raw, 0, c - srcC);
        if (!src && !ser) delete s.cells[rcAddr(r, c)];
        else s.cells[rcAddr(r, c)] = cell;
      }
    }
    if (dir === 'right') selEnd = rcAddr(box.r2, box.c2 + count);
    else { selectedAddr = rcAddr(box.r1, Math.max(0, box.c1 - count)); selEnd = rcAddr(box.r2, box.c2); }
  }
  const b2 = selBox();
  displayRows = Math.max(displayRows, b2.r2 + 2);
  displayCols = Math.max(displayCols, b2.c2 + 2);
  afterChange();
}
/** Ctrl+D / Ctrl+R: the first row (or column) of the selection is copied into the rest. */
function fillFromEdge(dir) {
  const box = selBox();
  const s = activeSheet();
  pushUndo();
  if (dir === 'down') {
    const from = box.r1 === box.r2 ? box.r1 - 1 : box.r1;
    if (from < 0) return;
    for (let c = box.c1; c <= box.c2; c++) {
      const src = s.cells[rcAddr(from, c)];
      for (let r = from + 1; r <= box.r2; r++) {
        if (!src) { delete s.cells[rcAddr(r, c)]; continue; }
        const cell = copyCell(src);
        if (String(src.raw).startsWith('=')) cell.raw = shiftFormula(src.raw, r - from, 0);
        s.cells[rcAddr(r, c)] = cell;
      }
    }
  } else {
    const from = box.c1 === box.c2 ? box.c1 - 1 : box.c1;
    if (from < 0) return;
    for (let r = box.r1; r <= box.r2; r++) {
      const src = s.cells[rcAddr(r, from)];
      for (let c = from + 1; c <= box.c2; c++) {
        if (!src) { delete s.cells[rcAddr(r, c)]; continue; }
        const cell = copyCell(src);
        if (String(src.raw).startsWith('=')) cell.raw = shiftFormula(src.raw, 0, c - from);
        s.cells[rcAddr(r, c)] = cell;
      }
    }
  }
  afterChange();
}
fillHandle.addEventListener('pointerdown', (e) => {
  e.preventDefault();
  e.stopPropagation();
  const box = selBox();
  const guide = document.createElement('div');
  guide.className = 'fill-guide';
  $('#gridWrap').appendChild(guide);
  let target = null;
  const onMove = (me) => {
    const td = document.elementFromPoint(me.clientX, me.clientY)?.closest?.('#excelGrid td[data-addr]');
    if (!td) return;
    const r = Number(td.dataset.r), c = Number(td.dataset.c);
    const down = r - box.r2, up = box.r1 - r, right = c - box.c2, left = box.c1 - c;
    const best = Math.max(down, up, right, left);
    if (best <= 0) { target = null; guide.hidden = true; return; }
    target = best === down ? ['down', down] : best === right ? ['right', right] : best === up ? ['up', up] : ['left', left];
    const g = { ...box };
    if (target[0] === 'down') g.r2 = r; else if (target[0] === 'up') g.r1 = r; else if (target[0] === 'right') g.c2 = c; else g.c1 = c;
    const a = document.querySelector(`#excelGrid td[data-addr="${rcAddr(g.r1, g.c1)}"]`).getBoundingClientRect();
    const z = document.querySelector(`#excelGrid td[data-addr="${rcAddr(g.r2, g.c2)}"]`)?.getBoundingClientRect() || td.getBoundingClientRect();
    const wrap = $('#gridWrap'); const wr = wrap.getBoundingClientRect();
    Object.assign(guide.style, { left: `${a.left - wr.left + wrap.scrollLeft}px`, top: `${a.top - wr.top + wrap.scrollTop}px`, width: `${z.right - a.left}px`, height: `${z.bottom - a.top}px` });
    guide.hidden = false;
  };
  const onUp = () => {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    guide.remove();
    if (target) fillTo(target[0], target[1]);
  };
  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
});

// Copy, cut and paste: between cells of Kid, formulas, formats and merged cells come
// along and formulas point at the same relative cells; from other programs (Excel,
// Google Sheets, a web page) the copied table arrives as rows and columns.
let kidClip = null;
function selectionAsText() {
  const box = selBox();
  const s = activeSheet();
  const rows = [];
  for (let r = box.r1; r <= Math.min(box.r2, displayRows - 1); r++) {
    const row = [];
    for (let c = box.c1; c <= Math.min(box.c2, displayCols - 1); c++) row.push(String(s.cells[rcAddr(r, c)]?.value ?? '').replace(/[\t\n]/g, ' '));
    rows.push(row.join('\t'));
  }
  return rows.join('\n');
}
function gridHasFocus() {
  if ($('#editorShell').hidden) return false;
  const a = document.activeElement;
  if (!a) return true;
  if (['INPUT', 'TEXTAREA', 'SELECT'].includes(a.tagName) || a.isContentEditable) return false;
  return true;
}
function copySelection(cut) {
  const box = selBox();
  const s = activeSheet();
  const cells = [];
  for (let r = box.r1; r <= Math.min(box.r2, displayRows - 1); r++) {
    const row = [];
    for (let c = box.c1; c <= Math.min(box.c2, displayCols - 1); c++) row.push(copyCell(s.cells[rcAddr(r, c)]));
    cells.push(row);
  }
  const merges = (s.merges || []).filter((m) => m.start_row >= box.r1 && m.end_row <= box.r2 && m.start_col >= box.c1 && m.end_col <= box.c2)
    .map((m) => ({ start_row: m.start_row - box.r1, end_row: m.end_row - box.r1, start_col: m.start_col - box.c1, end_col: m.end_col - box.c1 }));
  kidClip = { cells, merges, r0: box.r1, c0: box.c1, text: selectionAsText(), cut, sheet: activeSheetIdx };
  showToast(cut ? 'ตัดแล้ว วางที่เซลล์ปลายทางด้วย Ctrl+V' : `คัดลอก ${boxLabel(box)} แล้ว`);
}
function pasteAt(text) {
  const s = activeSheet();
  const at = selBox();
  pushUndo();
  const norm = (t) => String(t || '').replace(/\r/g, '').replace(/\n$/, '');
  if (kidClip && norm(text) === norm(kidClip.text)) {
    const { cells, merges } = kidClip;
    const dr = at.r1 - kidClip.r0, dc = at.c1 - kidClip.c0;
    if (kidClip.cut) {
      // Moving keeps formulas as they were and empties the old cells.
      const src = workbook.sheets[kidClip.sheet];
      cells.forEach((row, i) => row.forEach((_, j) => delete src.cells[rcAddr(kidClip.r0 + i, kidClip.c0 + j)]));
      src.merges = (src.merges || []).filter((m) => !merges.some((x) => x.start_row + kidClip.r0 === m.start_row && x.start_col + kidClip.c0 === m.start_col));
    }
    cells.forEach((row, i) => row.forEach((cell, j) => {
      const addr = rcAddr(at.r1 + i, at.c1 + j);
      if (!cell) { delete s.cells[addr]; return; }
      const copy = copyCell(cell);
      if (!kidClip.cut && String(copy.raw).startsWith('=')) copy.raw = shiftFormula(copy.raw, dr, dc);
      s.cells[addr] = copy;
    }));
    s.merges = (s.merges || []).filter((m) => !(m.start_row <= at.r1 + cells.length - 1 && m.end_row >= at.r1 && m.start_col <= at.c1 + cells[0].length - 1 && m.end_col >= at.c1));
    for (const m of merges) s.merges.push({ start_row: m.start_row + at.r1, end_row: m.end_row + at.r1, start_col: m.start_col + at.c1, end_col: m.end_col + at.c1 });
    selEnd = rcAddr(at.r1 + cells.length - 1, at.c1 + cells[0].length - 1);
    if (kidClip.cut) kidClip = null;
  } else {
    const rows = norm(text).split('\n').map((l) => l.split('\t'));
    rows.forEach((row, i) => row.forEach((v, j) => {
      const addr = rcAddr(at.r1 + i, at.c1 + j);
      if (!s.cells[addr]) s.cells[addr] = makeCell('');
      s.cells[addr].raw = v;
      s.cells[addr].value = v;
    }));
    selEnd = rcAddr(at.r1 + rows.length - 1, at.c1 + Math.max(...rows.map((r) => r.length)) - 1);
  }
  const b2 = selBox();
  displayRows = Math.max(displayRows, b2.r2 + 2);
  displayCols = Math.max(displayCols, b2.c2 + 2);
  afterChange();
}
document.addEventListener('copy', (e) => {
  if (!gridHasFocus()) return;
  e.preventDefault();
  copySelection(false);
  e.clipboardData.setData('text/plain', kidClip.text);
});
document.addEventListener('cut', (e) => {
  if (!gridHasFocus()) return;
  e.preventDefault();
  copySelection(true);
  e.clipboardData.setData('text/plain', kidClip.text);
});
document.addEventListener('paste', (e) => {
  if (!gridHasFocus()) return;
  e.preventDefault();
  pasteAt(e.clipboardData.getData('text/plain'));
});

// Right-click menu on cells and headings, as in Excel.
const ctx = document.createElement('div');
ctx.className = 'kid-ctx';
ctx.hidden = true;
ctx.innerHTML = `
  <button data-ctx="cut">ตัด<kbd>Ctrl+X</kbd></button>
  <button data-ctx="copy">คัดลอก<kbd>Ctrl+C</kbd></button>
  <button data-ctx="paste">วาง<kbd>Ctrl+V</kbd></button>
  <hr>
  <button data-ctx="insRow">แทรกแถวด้านบน</button>
  <button data-ctx="insCol">แทรกคอลัมน์ทางซ้าย</button>
  <button data-ctx="delRow">ลบแถว</button>
  <button data-ctx="delCol">ลบคอลัมน์</button>
  <hr>
  <button data-ctx="clear">ล้างเนื้อหา<kbd>Delete</kbd></button>
  <button data-ctx="merge">ผสานและจัดกึ่งกลาง</button>
  <button data-ctx="unmerge">ยกเลิกผสานเซลล์</button>`;
document.body.appendChild(ctx);
$('#excelGrid').addEventListener('contextmenu', (e) => {
  const td = e.target.closest('td[data-addr], th[data-col-hdr], th[data-row-hdr]');
  if (!td) return;
  e.preventDefault();
  // Right-click outside the selection selects that cell first.
  if (td.dataset.addr) {
    const { r, c } = cellRC(td.dataset.addr);
    const b = selBox();
    if (r < b.r1 || r > b.r2 || c < b.c1 || c > b.c2) selectCell(td.dataset.addr);
  }
  ctx.hidden = false;
  const w = ctx.offsetWidth, h = ctx.offsetHeight;
  ctx.style.left = `${Math.min(e.clientX, window.innerWidth - w - 6)}px`;
  ctx.style.top = `${Math.min(e.clientY, window.innerHeight - h - 6)}px`;
});
window.addEventListener('pointerdown', (e) => { if (!ctx.hidden && !e.target.closest('.kid-ctx')) ctx.hidden = true; }, true);
ctx.addEventListener('click', async (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  ctx.hidden = true;
  const act = b.dataset.ctx;
  if (act === 'copy' || act === 'cut') {
    copySelection(act === 'cut');
    try { await navigator.clipboard.writeText(kidClip.text); } catch { /* the Kid copy still works inside Kid */ }
  } else if (act === 'paste') {
    let text = kidClip?.text || '';
    try { text = await navigator.clipboard.readText(); } catch { /* use Kid's own copy */ }
    pasteAt(text);
  } else if (act === 'insRow') insertRows();
  else if (act === 'insCol') insertCols();
  else if (act === 'delRow') deleteRows();
  else if (act === 'delCol') deleteCols();
  else if (act === 'clear') clearContents();
  else if (act === 'merge') mergeSelection('center');
  else if (act === 'unmerge') mergeSelection('unmerge');
});

$('#btnAddRow').addEventListener('click', () => { displayRows += 10; renderGrid(); });
$('#btnAddCol').addEventListener('click', () => { displayCols += 4; renderGrid(); });
function addSheet() {
  const n = workbook.sheets.length + 1;
  workbook.sheets.push({ name: `Sheet${n}`, cells: {}, merges: [], col_widths: {}, row_heights: {}, max_row: 35, max_col: 14 });
  activeSheetIdx = n - 1;
  renderGrid();
}
$('#btnAddSheet').addEventListener('click', addSheet);
$('#btnAddSheet2').addEventListener('click', addSheet);

$('#btnApplyMargins').addEventListener('click', () => {
  pageMargins = {
    top: Math.max(0.3, Number($('#mTop').value) || 1.5),
    bottom: Math.max(0.3, Number($('#mBot').value) || 1.5),
    left: Math.max(0.3, Number($('#mLeft').value) || 1.5),
    right: Math.max(0.3, Number($('#mRight').value) || 1.5),
  };
  buildRulers();
  showToast(`ตั้งระยะขอบแล้ว (ซ้าย ${pageMargins.left} • บน ${pageMargins.top} ซม.)`);
});
$('#btnFitWidth').addEventListener('click', () => {
  const s = activeSheet();
  s.col_widths = {};
  for (const [addr, cell] of Object.entries(s.cells)) {
    const { c } = parseAddr(addr);
    const len = String(cell.value || '').length;
    s.col_widths[c] = Math.max(s.col_widths[c] || 76, Math.min(340, len * 8 + 26));
  }
  renderGrid();
  showToast('ปรับความกว้างคอลัมน์พอดีเนื้อหาแล้ว');
});

$('#btnSortColAsc').addEventListener('click', () => {
  pushUndo();
  const { c } = parseAddr(selectedAddr);
  const col = colLetters(c);
  const s = activeSheet();
  const vals = [];
  for (let r = 1; r < displayRows; r++) {
    if (s.cells[`${col}${r + 1}`]?.value) vals.push(s.cells[`${col}${r + 1}`]);
  }
  vals.sort((a, b) => a.value.localeCompare(b.value, 'th', { numeric: true }));
  vals.forEach((cell, i) => { s.cells[`${col}${i + 2}`] = cell; });
  renderGrid();
  showToast(`เรียงลำดับคอลัมน์ ${col} แล้ว`);
});

$('#chkRulers').addEventListener('change', (e) => {
  $('#kidHRulerRow').hidden = !e.target.checked;
  $('#kidVRulerWrap').hidden = !e.target.checked;
});
$('#chkGridlines').addEventListener('change', (e) => $('#excelGrid').classList.toggle('no-gridlines', !e.target.checked));

// Open / Save / Print / SQL
// On a computer the system's Open dialog is used, so the file's place is known and Save
// writes back to it (ingun-app.js); elsewhere the browser's file picker.
async function openFromComputer() {
  if (!IngUnApp.desktop) return $('#fileInput').click();
  try {
    const file = await IngUnApp.open('สมุดงาน Excel', ['xlsx', 'xls', 'xlsb', 'xlsm', 'xltx', 'xltm', 'csv', 'sql', 'mdb']);
    if (file) await handleOpenFile(file);
    IngUnApp.takeOpened(); // if the file could not be shown, the next document has no file
  } catch (e) {
    showToast(`เปิดไฟล์ไม่สำเร็จ: ${e}`);
  }
}

// What was last saved (or opened), to know whether closing needs to ask.
let savedState = null;
// Shown values are worked out again on opening, so only what was typed and set counts.
const stateNow = () => JSON.stringify(workbook, (k, v) => (k === 'value' ? undefined : v));
function markSaved() { savedState = stateNow(); }

async function handleOpenFile(file) {
  if (!file) return;
  const ext = (file.name.split('.').pop() || '').toLowerCase();
  const buf = new Uint8Array(await file.arrayBuffer());
  const title = file.name.replace(/\.[^.]+$/, '');
  if (ext === 'csv') {
    const lines = new TextDecoder().decode(buf).split(/\r?\n/).filter(Boolean);
    const cells = {};
    let maxC = 0;
    lines.forEach((l, r) => l.split(',').forEach((v, c) => { maxC = Math.max(maxC, c + 1); cells[`${colLetters(c)}${r + 1}`] = makeCell(v, v, { has_border: true }); }));
    openWorkbook({ title, author: 'CSV', source_format: 'csv', sheets: [{ name: title, cells, merges: [], col_widths: {}, row_heights: {}, max_row: lines.length, max_col: maxC }] });
    return;
  }
  if (!invoke) return showToast('กรุณาเปิดผ่านแอป IngUn Kid.app');
  if (ext === 'sql') {
    const wb = await invoke('kid_import_sql', { sql: new TextDecoder().decode(buf), title });
    openWorkbook(wb);
    return;
  }
  const b64 = b64FromBytes(buf);
  if (ext === 'xls' || ext === 'mdb' || ext === 'xlsb') {
    const info = await invoke('legacy_inspect_base64', { extension: ext, base64Data: b64 });
    const cells = {};
    (info.extracted_strings || []).forEach((s, i) => { cells[`A${i + 1}`] = makeCell(s, s, { has_border: true }); });
    openWorkbook({ title, author: ext, source_format: ext, sheets: [{ name: `Import_${ext}`, cells, merges: [], col_widths: { 0: 420 }, row_heights: {}, max_row: Math.max(25, (info.extracted_strings || []).length), max_col: 10 }] });
    return;
  }
  try {
    const wb = await invoke('kid_import_xlsx', { base64Data: b64 });
    wb.title = title;
    openWorkbook(wb);
    const s = activeSheet();
    $('#importBanner').hidden = false;
    $('#importBanner').innerHTML = `<span>✅ <b>${escapeHtml(file.name)}</b> — ${wb.sheets.length} แผ่นงาน • ${s.max_row} แถว × ${s.max_col} คอลัมน์ • ผสานเซลล์ ${s.merges?.length || 0} จุด</span><button class="pane-close" onclick="this.parentElement.hidden=true">✕</button>`;
    saveRecent(wb);
  } catch (e) { showToast(`เปิด .xlsx ไม่สำเร็จ: ${e}`); }
}

async function saveXlsx(toDisk = false) {
  // On a computer: back to the open file, or (the first time, or Save As) where the
  // user chooses. Answers true once saved.
  workbook.title = $('#wbTitle').value.trim() || 'Book1';
  saveRecent(workbook);
  if (!invoke) { showToast('บันทึกในรายการล่าสุดแล้ว'); return false; }
  try {
    const b64 = await invoke('kid_export_xlsx', { workbook });
    if (IngUnApp.desktop) {
      const dest = await IngUnApp.save({ title: workbook.title, kind: 'xlsx', base64: b64, saveAs: toDisk });
      if (!dest) return false;
      workbook.title = IngUnApp.titleFromPath(dest);
      $('#wbTitle').value = workbook.title;
      showToast(`บันทึกแล้วที่ ${dest}`);
    } else if (toDisk) {
      const dest = await invoke('kid_save_file_dialog', { filename: `${workbook.title}.xlsx`, base64Data: b64 });
      showToast(`บันทึกแล้วที่ ${dest}`);
    } else {
      downloadBase64(b64, `${workbook.title}.xlsx`, 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet');
      showToast('บันทึก .xlsx สำเร็จ');
    }
    $('#wbStatus').textContent = 'บันทึกแล้ว';
    markSaved();
    return true;
  } catch (e) { showToast(`บันทึกไม่สำเร็จ: ${e}`); return false; }
}

// ---- Print and Export PDF (ingun-print.js) ------------------------------------
// The used part of the sheet, drawn at 100% without row and column headings, as
// Excel prints it: cell borders print, the screen's gridlines do not.
function usedRange(sheet) {
  let maxR = -1, maxC = -1;
  const parse = (addr) => {
    const m = /^([A-Z]+)(\d+)$/.exec(addr);
    if (!m) return null;
    let c = 0;
    for (const ch of m[1]) c = c * 26 + (ch.charCodeAt(0) - 64);
    return [Number(m[2]) - 1, c - 1];
  };
  for (const [addr, cell] of Object.entries(sheet.cells || {})) {
    if (!cell || !(String(cell.value ?? '') !== '' || cell.bg || cell.has_border)) continue;
    const rc = parse(addr);
    if (!rc) continue;
    maxR = Math.max(maxR, rc[0]);
    maxC = Math.max(maxC, rc[1]);
  }
  for (const m of sheet.merges || []) {
    if (maxR >= m.start_row && maxC >= m.start_col) { maxR = Math.max(maxR, m.end_row); maxC = Math.max(maxC, m.end_col); }
  }
  return maxR < 0 ? null : { rows: maxR + 1, cols: maxC + 1 };
}

function printJob() {
  workbook.title = $('#wbTitle').value.trim() || 'Book1';
  const sheet = activeSheet();
  const used = usedRange(sheet);
  let widthPx = 0;
  if (used) for (let c = 0; c < used.cols; c++) widthPx += sheet.col_widths?.[c] || 96;
  // A4 with 1.5 cm margins: 18 cm across in portrait, 26.7 cm in landscape.
  const cmPx = 96 / 2.54;
  const wide = widthPx > 18 * cmPx;
  const room = (wide ? 26.7 : 18) * cmPx;
  const fit = widthPx > room ? room / widthPx : 1;
  return {
    title: workbook.title,
    page: wide ? { width: '29.7cm', height: '21cm', margin: '15mm' } : { width: '21cm', height: '29.7cm', margin: '15mm' },
    build() {
      if (!used) { showToast('แผ่นงานนี้ยังไม่มีข้อมูลให้พิมพ์'); return null; }
      const { origin, skip } = buildMergeMaps(sheet);
      const base = getComputedStyle($('#excelGrid'));
      let html = `<table class="ip-sheet" style="border-collapse:collapse;table-layout:fixed;width:${widthPx}px;font-family:${base.fontFamily};font-size:${base.fontSize};zoom:${fit}"><colgroup>`;
      for (let c = 0; c < used.cols; c++) html += `<col style="width:${sheet.col_widths?.[c] || 96}px">`;
      html += '</colgroup><tbody>';
      for (let r = 0; r < used.rows; r++) {
        html += `<tr style="height:${sheet.row_heights?.[r] || 24}px">`;
        for (let c = 0; c < used.cols; c++) {
          const key = `${r},${c}`;
          if (skip.has(key)) continue;
          const cell = sheet.cells[`${colLetters(c)}${r + 1}`];
          const merge = origin.get(key);
          const span = merge ? `${merge.colspan > 1 ? ` colspan="${merge.colspan}"` : ''}${merge.rowspan > 1 ? ` rowspan="${merge.rowspan}"` : ''}` : '';
          const st = ['padding:2px 6px', 'vertical-align:middle', 'line-height:1.25', 'overflow:hidden'];
          st.push(cell?.wrap_thai ? 'white-space:pre-wrap;word-break:break-word' : 'white-space:nowrap');
          if (cell?.has_border) st.push('border:1px solid #334155');
          if (cell?.bold) st.push('font-weight:700');
          if (cell?.italic) st.push('font-style:italic');
          if (cell?.bg) st.push(`background:${cell.bg}`);
          if (cell?.color) st.push(`color:${cell.color}`);
          if (cell?.align) st.push(`text-align:${cell.align === 'thai_distribute' ? 'justify' : cell.align}`);
          if (cell?.font_size) st.push(`font-size:${cell.font_size}px`);
          if (cell?.font_family) st.push(`font-family:'${cell.font_family}',sans-serif`);
          html += `<td${span} style="${st.join(';')}">${cell ? escapeHtml(cell.value) : ''}</td>`;
        }
        html += '</tr>';
      }
      html += '</tbody></table>';
      const box = document.createElement('div');
      box.className = 'ip-page';
      box.innerHTML = html;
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

async function printWorkbook() {
  try { await IngUnPrint.print(printJob()); } catch (e) { showToast(`พิมพ์ไม่สำเร็จ: ${e}`); }
}

// Modals
async function openFnModal() {
  $('#fnModal').hidden = false;
  const fns = invoke ? await invoke('kid_list_functions') : ['SUM','AVERAGE','MIN','MAX','COUNT','IF','BAHTTEXT','ROUND','PMT','VLOOKUP'];
  $('#fnGrid').innerHTML = fns.map((f) => `<span class="fn-pill" data-ins="${f}">${f}()</span>`).join('');
  $$('.fn-pill').forEach((p) => p.addEventListener('click', () => {
    $('#formulaInput').value = `=${p.dataset.ins}(`;
    $('#fnModal').hidden = true;
    $('#formulaInput').focus();
  }));
}
['#btnShowFns', '#btnHelpFns'].forEach((id) => $(id).addEventListener('click', openFnModal));

function showShortcuts() {
  $('#guideTitle').textContent = '⌨️ คีย์ลัดทั้งหมดใน IngUn Kid (รองรับ Ctrl และ Command ⌘)';
  $('#guideBody').innerHTML = `<div class="guide-box"><ul>
    <li><b>⌘/Ctrl + S:</b> บันทึก .xlsx • <b>⌘/Ctrl + Shift + S:</b> ส่งออก PDF</li>
    <li><b>⌘/Ctrl + O:</b> เปิดไฟล์ • <b>⌘/Ctrl + N:</b> สมุดงานเปล่าใหม่ • <b>⌘/Ctrl + P:</b> พิมพ์</li>
    <li><b>⌘/Ctrl + Z / Y:</b> เลิกทำ / ทำซ้ำ</li>
    <li><b>⌘/Ctrl + + / - / 0:</b> ขยาย / ย่อ / รีเซ็ตขนาดตาราง 100% (หรือ ⌘/Ctrl + หมุนลูกกลิ้งเมาส์)</li>
    <li><b>⌘/Ctrl + B / I:</b> ตัวหนา / ตัวเอียง • <b>⌘/Ctrl + F:</b> ค้นหาในตาราง</li>
    <li><b>ลูกศร ⬆️⬇️⬅️➡️ / Tab / Enter:</b> เลื่อนเซลล์ • <b>F2 / ดับเบิลคลิก:</b> แก้ไขเซลล์ • <b>Delete:</b> ล้างเซลล์</li>
  </ul></div>`;
  $('#guideModal').hidden = false;
}
$('#btnHelpShortcuts').addEventListener('click', showShortcuts);

$('#btnFindModal').addEventListener('click', () => { $('#findModal').hidden = false; $('#findInput').focus(); });
$('#btnDoFind').addEventListener('click', () => {
  const q = $('#findInput').value.trim().toLowerCase();
  if (!q) return;
  const entries = Object.entries(activeSheet().cells);
  const hit = entries.find(([addr, c]) => addr !== selectedAddr && String(c.value).toLowerCase().includes(q));
  if (hit) { selectedAddr = hit[0]; highlightSelection(); document.querySelector(`td[data-addr="${selectedAddr}"]`)?.scrollIntoView({ block: 'center', inline: 'center' }); $('#findModal').hidden = true; }
  else showToast(`ไม่พบ “${q}”`);
});

$('#btnExportSql').addEventListener('click', async () => {
  if (!invoke) return showToast('ใช้งานได้ในแอป IngUn Kid.app');
  const sql = await invoke('kid_export_sql', { sheet: activeSheet(), tableName: activeSheet().name || 'sheet_data' });
  const url = URL.createObjectURL(new Blob([sql], { type: 'text/sql;charset=utf-8' }));
  const a = document.createElement('a'); a.href = url; a.download = `${$('#wbTitle').value}.sql`; a.click();
  URL.revokeObjectURL(url);
  showToast('ส่งออก .sql สำเร็จ');
});

['#btnOpenFile', '#btnOpenFile2', '#btnFileOpen'].forEach((id) => $(id).addEventListener('click', () => openFromComputer()));
$('#fileInput').addEventListener('change', (e) => { handleOpenFile(e.target.files?.[0]); e.target.value = ''; });
['#btnQuickSave', '#btnFileSave'].forEach((id) => $(id).addEventListener('click', () => saveXlsx(false)));
$('#btnFileSaveDisk').addEventListener('click', () => saveXlsx(true));
['#btnExportPdf', '#btnFilePdf'].forEach((id) => $(id).addEventListener('click', exportPdf));
['#btnPrint', '#btnFilePrint'].forEach((id) => $(id).addEventListener('click', printWorkbook));
['#btnRecalc', '#btnRecalc2'].forEach((id) => $(id).addEventListener('click', recalcSheet));
$('#btnUndo').addEventListener('click', undo);
$('#btnRedo').addEventListener('click', redo);
$('#btnNewWb').addEventListener('click', () => openWorkbook(TEMPLATES.blank()));
$$('[data-close]').forEach((b) => b.addEventListener('click', () => ($('#' + b.dataset.close).hidden = true)));

function setZoom(v) {
  zoomPct = Math.max(30, Math.min(200, Number(v) || 100));
  document.documentElement.style.setProperty('--zoom', String(zoomPct / 100));
  $('#zoomRange').value = String(zoomPct);
  $('#sbZoom').textContent = `${zoomPct}%`;
  buildRulers();
  renderGrid();
}
$('#zoomRange').addEventListener('input', (e) => setZoom(e.target.value));
$('#btnZoomOut').addEventListener('click', () => setZoom(zoomPct - 10));
$('#btnZoomIn').addEventListener('click', () => setZoom(zoomPct + 10));
$('#btnZoomReset').addEventListener('click', () => setZoom(100));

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
      const km = head.match(/\(([^)]*(?:Cmd|Ctrl|⌘|Enter|Delete)[^)]*)\)/i);
      const clean = head.replace(/\(([^)]*(?:Cmd|Ctrl|⌘|Enter|Delete)[^)]*)\)/i, '').trim();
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

// Complete Hotkeys (Ctrl + Command ⌘ + Arrow navigation)
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { $$('.modal').forEach((m) => (m.hidden = true)); return; }
  // Matched by the physical key (event.code): works with the Thai keyboard layout and
  // with Cmd on a Mac as well as Ctrl on Windows and Linux.
  const K = (key, o) => IngUnApp.is(e, key, o);
  if (e.code === 'F12' && !$('#editorShell').hidden) { e.preventDefault(); saveXlsx(true); return; }
  if (e.metaKey || e.ctrlKey) {
    if (K('O')) { e.preventDefault(); openFromComputer(); return; }
    if (K('N')) { e.preventDefault(); openWorkbook(TEMPLATES.blank()); return; }
    // Typing in a cell or a box: its own undo and text shortcuts.
    const typing = ['INPUT', 'TEXTAREA'].includes(document.activeElement?.tagName) || document.activeElement?.isContentEditable;
    if (K('A')) {
      // Select all: the text being typed, or every cell; never the menus and toolbars.
      if (typing) return;
      e.preventDefault();
      if ($('#editorShell').hidden) return;
      allSelected = true;
      highlightSelection();
      return;
    }
    if ($('#editorShell').hidden) return;
    if (K('S', { shift: true })) { e.preventDefault(); exportPdf(); }
    else if (K('S')) { e.preventDefault(); saveXlsx(false); }
    else if (K('P')) { e.preventDefault(); printWorkbook(); }
    else if (typing) return;
    else if (K('Z', { shift: true }) || K('Y')) { e.preventDefault(); redo(); }
    else if (K('Z')) { e.preventDefault(); undo(); }
    else if (K('B')) { e.preventDefault(); $('#btnBold').click(); }
    else if (K('I')) { e.preventDefault(); $('#btnItalic').click(); }
    else if (K('F')) { e.preventDefault(); $('#btnFindModal').click(); }
    else if (K('L')) { e.preventDefault(); mutateCell((c) => (c.align = 'left')); }
    else if (K('E')) { e.preventDefault(); mutateCell((c) => (c.align = 'center')); }
    // As in Excel: Ctrl+D fills down and Ctrl+R fills right from the first row or column.
    else if (K('D')) { e.preventDefault(); fillFromEdge('down'); }
    else if (K('R')) { e.preventDefault(); fillFromEdge('right'); }
    else if (K('U')) { e.preventDefault(); const v = !activeCell()?.underline; mutateCell((c) => (c.underline = v)); }
    else if (K('1', { shift: true })) { e.preventDefault(); mutateCell((c) => (c.num_fmt = '#,##0.00')); }
    else if (K('5', { shift: true })) { e.preventDefault(); mutateCell((c) => (c.num_fmt = '0%')); }
    else if (e.code === 'Space' && e.shiftKey === false) { e.preventDefault(); const a = cellRC(selectedAddr); selectedAddr = rcAddr(0, a.c); selEnd = rcAddr(displayRows - 1, a.c); allSelected = false; highlightSelection(); }
    else if (K('Equal') || K('Equal', { shift: true }) || e.code === 'NumpadAdd') { e.preventDefault(); setZoom(zoomPct + 10); }
    else if (K('Minus') || e.code === 'NumpadSubtract') { e.preventDefault(); setZoom(zoomPct - 10); }
    else if (K('0') || e.code === 'Numpad0') { e.preventDefault(); setZoom(100); }
    return;
  }
  if ($('#editorShell').hidden) return;
  const activeTag = document.activeElement?.tagName;
  if (activeTag === 'INPUT' || activeTag === 'SELECT' || activeTag === 'TEXTAREA' || document.activeElement?.isContentEditable) return;

  const cellTd = () => document.querySelector(`#excelGrid td[data-addr="${selectedAddr}"]`);
  const arrows = { ArrowDown: 'down', ArrowUp: 'up', ArrowRight: 'right', ArrowLeft: 'left' };
  if (arrows[e.key]) { e.preventDefault(); moveSelection(arrows[e.key], e.shiftKey, e.ctrlKey || e.metaKey); }
  else if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); moveSelection('down'); }
  else if (e.key === 'Enter' && e.shiftKey) { e.preventDefault(); moveSelection('up'); }
  else if (e.key === 'Tab' && !e.shiftKey) { e.preventDefault(); moveSelection('right'); }
  else if (e.key === 'Tab' && e.shiftKey) { e.preventDefault(); moveSelection('left'); }
  else if (e.key === 'Home') { e.preventDefault(); selectCell(rcAddr((e.ctrlKey || e.metaKey) ? 0 : cellRC(selectedAddr).r, 0), e.shiftKey); }
  else if (e.key === 'Delete') { e.preventDefault(); clearContents(); }
  else if (e.key === 'Backspace') { e.preventDefault(); startInlineEdit(cellTd(), ''); }
  else if (e.key === 'F2') { e.preventDefault(); startInlineEdit(cellTd()); }
  else if (e.key.length === 1 && !e.altKey && !e.isComposing) {
    // Typing on a selected cell starts a new entry in it, as in Excel.
    e.preventDefault();
    startInlineEdit(cellTd(), e.key);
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
renderRecents();
initScreenTips();

// Closing the window with unsaved changes asks first (ingun-app.js).
IngUnApp.guardClose({
  isDirty: () => !$('#editorShell').hidden && savedState != null && stateNow() !== savedState,
  save: () => saveXlsx(false),
  name: () => $('#wbTitle').value.trim() || 'Book1',
});
