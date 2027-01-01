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
    align: opts.align || 'left', wrap_thai: opts.wrap_thai ?? true,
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
      if (cell?.has_border) cls.push('has-border');
      if (cell?.wrap_thai) cls.push('wrap-thai');

      const st = [];
      if (cell?.bold) st.push('font-weight:700');
      if (cell?.italic) st.push('font-style:italic');
      if (cell?.bg) st.push(`background:${cell.bg}`);
      if (cell?.color) st.push(`color:${cell.color}`);
      if (cell?.align) st.push(`text-align:${cell.align === 'thai_distribute' ? 'justify' : cell.align}`);
      if (cell?.font_size) st.push(`font-size:${cell.font_size * scale}px`);
      if (cell?.font_family) st.push(`font-family:'${cell.font_family}',sans-serif`);

      html += `<td ${attrs.join(' ')} class="${cls.join(' ')}" style="${st.join(';')}">${cell ? escapeHtml(cell.value) : ''}</td>`;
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

function bindHeaderResizers() {
  $$('[data-cresize]').forEach((h) => h.addEventListener('mousedown', (ev) => {
    ev.preventDefault(); ev.stopPropagation();
    const c = Number(h.dataset.cresize);
    const th = h.parentElement;
    const startX = ev.clientX;
    const startW = activeSheet().col_widths?.[c] || (th.getBoundingClientRect().width / (zoomPct / 100));
    const guide = $('#resizeGuideV');
    guide.hidden = false;
    const onMove = (me) => { guide.style.left = `${me.clientX}px`; };
    const onUp = (me) => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
      guide.hidden = true;
      if (!activeSheet().col_widths) activeSheet().col_widths = {};
      activeSheet().col_widths[c] = Math.max(36, Math.round(startW + (me.clientX - startX) / (zoomPct / 100)));
      renderGrid();
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  }));

  $$('[data-rresize]').forEach((h) => h.addEventListener('mousedown', (ev) => {
    ev.preventDefault(); ev.stopPropagation();
    const r = Number(h.dataset.rresize);
    const tr = h.closest('tr');
    const startY = ev.clientY;
    const startH = activeSheet().row_heights?.[r] || (tr.getBoundingClientRect().height / (zoomPct / 100));
    const guide = $('#resizeGuideH');
    guide.hidden = false;
    const onMove = (me) => { guide.style.top = `${me.clientY}px`; };
    const onUp = (me) => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
      guide.hidden = true;
      if (!activeSheet().row_heights) activeSheet().row_heights = {};
      activeSheet().row_heights[r] = Math.max(18, Math.round(startH + (me.clientY - startY) / (zoomPct / 100)));
      renderGrid();
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  }));
}

function renderSheetTabs() {
  $('#sheetTabs').innerHTML = workbook.sheets.map((s, i) => `<button class="stab ${i === activeSheetIdx ? 'active' : ''}" data-sidx="${i}">${escapeHtml(s.name)}</button>`).join('');
  $$('.stab').forEach((b) => b.addEventListener('click', () => {
    activeSheetIdx = Number(b.dataset.sidx);
    const s = activeSheet();
    displayCols = Math.max(14, s.max_col || 14);
    displayRows = Math.max(40, s.max_row || 40);
    selectedAddr = 'A1';
    renderGrid();
  }));
}

function highlightSelection() {
  $('#excelGrid').classList.toggle('all-selected', allSelected);
  $$('#excelGrid td.selected').forEach((td) => td.classList.remove('selected'));
  $$('#excelGrid th.active-hdr').forEach((th) => th.classList.remove('active-hdr'));
  const td = document.querySelector(`#excelGrid td[data-addr="${selectedAddr}"]`);
  if (td) {
    td.classList.add('selected');
    document.querySelector(`[data-row-hdr="${td.dataset.r}"]`)?.classList.add('active-hdr');
    document.querySelector(`[data-col-hdr="${td.dataset.c}"]`)?.classList.add('active-hdr');
  }
  $('#nameBox').value = allSelected ? `A1:${colLetters(displayCols - 1)}${displayRows}` : selectedAddr;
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
  $('#sbStats').textContent = !isNaN(num) ? `ค่า: ${num.toLocaleString('th-TH', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}` : (cell?.value ? `${cell.value.length} ตัวอักษร` : 'เซลล์ว่าง');
}

async function recalcSheet() {
  const sheet = activeSheet();
  if (!invoke) return;
  try {
    const rawMap = {};
    for (const [k, v] of Object.entries(sheet.cells)) rawMap[k] = v.raw;
    const out = await invoke('kid_recalculate', { cells: rawMap });
    for (const [k, val] of Object.entries(out)) {
      if (!sheet.cells[k]) continue;
      if (sheet.cells[k].num_fmt?.includes('#,##0.00') && !isNaN(parseFloat(val))) {
        sheet.cells[k].value = parseFloat(val).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
      } else if (sheet.cells[k].num_fmt === '#,##0' && !isNaN(parseFloat(val))) {
        sheet.cells[k].value = Math.round(parseFloat(val)).toLocaleString('en-US');
      } else {
        sheet.cells[k].value = val;
      }
    }
    renderGrid();
  } catch (e) { showToast(`คำนวณสูตรไม่สำเร็จ: ${e}`); }
}

function setCellValue(addr, rawText) {
  pushUndo();
  const sheet = activeSheet();
  if (!sheet.cells[addr]) sheet.cells[addr] = makeCell(rawText, rawText);
  else { sheet.cells[addr].raw = rawText; sheet.cells[addr].value = rawText; }
  if ($('#chkAutoSave').checked) saveRecent(workbook);
  if (String(rawText).startsWith('=')) recalcSheet();
  else renderGrid();
}

function mutateCell(fn) {
  pushUndo();
  const s = activeSheet();
  if (allSelected) {
    // Every cell that has something in it (empty cells take the format when typed into).
    Object.values(s.cells).forEach(fn);
    renderGrid();
    return;
  }
  if (!s.cells[selectedAddr]) s.cells[selectedAddr] = makeCell('');
  fn(s.cells[selectedAddr]);
  renderGrid();
}

// Grid events
$('#excelGrid').addEventListener('click', (e) => {
  const td = e.target.closest('td');
  if (!td) return;
  selectedAddr = td.dataset.addr;
  allSelected = false;
  highlightSelection();
});
// Moves the selected cell, as the arrow, Enter and Tab keys do in Excel.
function moveSelection(dir) {
  allSelected = false;
  const { r, c } = parseAddr(selectedAddr);
  const nr = dir === 'down' ? Math.min(displayRows - 1, r + 1) : dir === 'up' ? Math.max(0, r - 1) : r;
  const nc = dir === 'right' ? Math.min(displayCols - 1, c + 1) : dir === 'left' ? Math.max(0, c - 1) : c;
  selectedAddr = `${colLetters(nc)}${nr + 1}`;
  highlightSelection();
  document.querySelector(`#excelGrid td[data-addr="${selectedAddr}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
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
$('#btnBold').addEventListener('click', () => mutateCell((c) => (c.bold = !c.bold)));
$('#btnItalic').addEventListener('click', () => mutateCell((c) => (c.italic = !c.italic)));
$('#btnBorder').addEventListener('click', () => mutateCell((c) => (c.has_border = !c.has_border)));
$('#btnWrapThai').addEventListener('click', () => mutateCell((c) => (c.wrap_thai = !c.wrap_thai)));
$('#cellBg').addEventListener('input', (e) => mutateCell((c) => (c.bg = e.target.value)));
$('#cellColor').addEventListener('input', (e) => mutateCell((c) => (c.color = e.target.value)));
$('#btnClearCell').addEventListener('click', () => {
  pushUndo();
  if (allSelected) activeSheet().cells = {};
  else delete activeSheet().cells[selectedAddr];
  renderGrid();
});
$$('[data-align]').forEach((b) => b.addEventListener('click', () => mutateCell((c) => (c.align = b.dataset.align))));

$('#btnMergeRight').addEventListener('click', () => {
  pushUndo();
  const { r, c } = parseAddr(selectedAddr);
  const s = activeSheet();
  if (!s.merges) s.merges = [];
  const ex = s.merges.find((m) => m.start_row === r && m.start_col === c);
  if (ex) ex.end_col += 1;
  else s.merges.push({ start_row: r, start_col: c, end_row: r, end_col: c + 1 });
  renderGrid();
  showToast('ผสานเซลล์ทางขวาแล้ว');
});
$('#btnUnmerge').addEventListener('click', () => {
  pushUndo();
  const { r, c } = parseAddr(selectedAddr);
  activeSheet().merges = (activeSheet().merges || []).filter((m) => !(r >= m.start_row && r <= m.end_row && c >= m.start_col && c <= m.end_col));
  renderGrid();
  showToast('ยกเลิกการผสานเซลล์แล้ว');
});

$('#btnFmtComma').addEventListener('click', () => mutateCell((c) => {
  c.num_fmt = '#,##0.00';
  const n = parseFloat(String(c.value).replace(/,/g, ''));
  if (!isNaN(n)) c.value = n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}));
$('#btnFmtInt').addEventListener('click', () => mutateCell((c) => {
  c.num_fmt = '#,##0';
  const n = parseFloat(String(c.value).replace(/,/g, ''));
  if (!isNaN(n)) c.value = Math.round(n).toLocaleString('en-US');
}));
$('#btnFmtPct').addEventListener('click', () => mutateCell((c) => {
  const n = parseFloat(c.raw);
  if (!isNaN(n)) c.value = `${(n * 100).toFixed(2)}%`;
}));
$('#btnFmtBaht').addEventListener('click', () => {
  const { r, c } = parseAddr(selectedAddr);
  const src = c > 0 ? `${colLetters(c - 1)}${r + 1}` : selectedAddr;
  setCellValue(selectedAddr, `=BAHTTEXT(${src})`);
});
$('#btnAutoSum').addEventListener('click', () => {
  const { r, c } = parseAddr(selectedAddr);
  const col = colLetters(c);
  if (r >= 1) setCellValue(selectedAddr, `=SUM(${col}1:${col}${r})`);
});
$$('[data-fn]').forEach((b) => b.addEventListener('click', () => {
  const fn = b.dataset.fn;
  const { r, c } = parseAddr(selectedAddr);
  const col = colLetters(c);
  if (fn === 'BAHTTEXT') setCellValue(selectedAddr, `=BAHTTEXT(${c > 0 ? colLetters(c - 1) : col}${r + 1})`);
  else setCellValue(selectedAddr, `=${fn}(${col}1:${col}${Math.max(1, r)})`);
}));

$('#btnInsRowAbove').addEventListener('click', () => {
  pushUndo();
  const { r } = parseAddr(selectedAddr);
  const s = activeSheet();
  const next = {};
  for (const [addr, cell] of Object.entries(s.cells)) {
    const p = parseAddr(addr);
    next[`${colLetters(p.c)}${p.r >= r ? p.r + 2 : p.r + 1}`] = cell;
  }
  s.cells = next;
  displayRows += 1;
  renderGrid();
  showToast(`แทรกแถวที่ ${r + 1} แล้ว`);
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
const stateNow = () => JSON.stringify(workbook);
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
    else if (K('R')) { e.preventDefault(); mutateCell((c) => (c.align = 'right')); }
    else if (K('Equal') || K('Equal', { shift: true }) || e.code === 'NumpadAdd') { e.preventDefault(); setZoom(zoomPct + 10); }
    else if (K('Minus') || e.code === 'NumpadSubtract') { e.preventDefault(); setZoom(zoomPct - 10); }
    else if (K('0') || e.code === 'Numpad0') { e.preventDefault(); setZoom(100); }
    return;
  }
  if ($('#editorShell').hidden) return;
  const activeTag = document.activeElement?.tagName;
  if (activeTag === 'INPUT' || activeTag === 'SELECT' || activeTag === 'TEXTAREA' || document.activeElement?.isContentEditable) return;

  const cellTd = () => document.querySelector(`#excelGrid td[data-addr="${selectedAddr}"]`);
  if (e.key === 'ArrowDown' || (e.key === 'Enter' && !e.shiftKey)) { e.preventDefault(); moveSelection('down'); }
  else if (e.key === 'ArrowUp' || (e.key === 'Enter' && e.shiftKey)) { e.preventDefault(); moveSelection('up'); }
  else if (e.key === 'ArrowRight' || (e.key === 'Tab' && !e.shiftKey)) { e.preventDefault(); moveSelection('right'); }
  else if (e.key === 'ArrowLeft' || (e.key === 'Tab' && e.shiftKey)) { e.preventDefault(); moveSelection('left'); }
  else if (e.key === 'Delete') { e.preventDefault(); $('#btnClearCell').click(); }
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
