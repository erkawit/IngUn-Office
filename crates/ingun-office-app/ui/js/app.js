// IngUn Office — the hub: open the apps, check for a new release, manage the fonts
// the three apps share, open the manuals and send feedback.
const invoke = window.__TAURI__?.core?.invoke;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const SITE = 'https://ingun-office.vercel.app/';
let version = '0.1.8';

let toastTimer;
function showToast(msg) {
  const el = $('#toast');
  el.textContent = msg;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.hidden = true), 3200);
}
const esc = (v) => String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

// ---------------------------------------------------------------- navigation
function go(page) {
  $$('.nav-it').forEach((b) => b.classList.toggle('on', b.dataset.go === page));
  $$('.page').forEach((p) => p.classList.toggle('on', p.id === `page-${page}`));
  window.scrollTo({ top: 0 });
  if (page === 'fonts') renderFonts();
}
$$('[data-go]').forEach((b) => b.addEventListener('click', () => go(b.dataset.go)));

async function openSite(path) {
  const url = path.startsWith('http') ? path : SITE + path.replace(/^\//, '');
  if (invoke) {
    try { await invoke('office_open_url', { url }); return; } catch (e) { /* phones: fall back */ }
  }
  window.open(url, '_blank', 'noopener');
}
$$('[data-url]').forEach((b) => b.addEventListener('click', () => openSite(b.dataset.url)));
$$('[data-manual]').forEach((b) => b.addEventListener('click', () => openSite(`manual/${b.dataset.manual}`)));

// ---------------------------------------------------------------- apps
async function detectApps() {
  if (!invoke) {
    ['#statusKean', '#statusKid', '#statusKui'].forEach((s) => { $(s).textContent = 'เปิดในแอป'; });
    return;
  }
  try {
    const info = await invoke('get_suite_info');
    version = info.version;
    $('#sideVer').textContent = `v${info.version}`;
    $('#verCurrent').textContent = `v${info.version}`;
    $('#osInfo').textContent = `${info.os} • ${info.arch}`;
    const detected = await invoke('office_detect_installed_apps');
    for (const [id, sel] of [['kean', '#statusKean'], ['kid', '#statusKid'], ['kui', '#statusKui']]) {
      const st = detected[id];
      const badge = $(sel);
      const mobile = /android|ios/i.test(info.os);
      if (st?.installed) {
        badge.textContent = 'ติดตั้งแล้ว';
        badge.className = 'badge ok';
        badge.title = st.path || '';
      } else {
        badge.textContent = mobile ? 'ดูที่หน้าจอหลัก' : 'ยังไม่ติดตั้ง';
        badge.className = mobile ? 'badge' : 'badge miss';
      }
    }
    const saved = await invoke('office_get_install_state');
    $('#chkKean').checked = saved.install_kean !== false;
    $('#chkKid').checked = saved.install_kid !== false;
    $('#chkKui').checked = saved.install_kui !== false;
  } catch (e) {
    showToast(`โหลดข้อมูลไม่สำเร็จ: ${e}`);
  }
}

$$('[data-launch]').forEach((btn) =>
  btn.addEventListener('click', async () => {
    const appId = btn.dataset.launch;
    if (!invoke) return showToast('เปิดโปรแกรมได้จากแอป IngUn Office ที่ติดตั้งในเครื่อง');
    try {
      showToast(await invoke('office_launch_app', { appId }));
    } catch (e) {
      showToast(`${e}`);
      if (String(e).includes('ติดตั้ง')) go('updates');
    }
  })
);

$('#btnApplyInstall').addEventListener('click', async () => {
  if (!invoke) return showToast('บันทึกได้ในแอป IngUn Office');
  try {
    await invoke('office_apply_install_selection', {
      selection: { install_kean: $('#chkKean').checked, install_kid: $('#chkKid').checked, install_kui: $('#chkKui').checked, install_dir: '/Applications' },
    });
    showToast('บันทึกการเลือกแล้ว');
  } catch (e) {
    showToast(`บันทึกไม่สำเร็จ: ${e}`);
  }
});

// ---------------------------------------------------------------- updates
/** Release notes are Markdown; only headings and list items are shown, as text. */
function notesHtml(md) {
  const out = [];
  let list = false;
  for (const raw of String(md || '').split(/\r?\n/)) {
    const line = raw.trim();
    const item = line.match(/^[-*]\s+(.*)/);
    const head = line.match(/^#{1,4}\s+(.*)/);
    if (item) {
      if (!list) { out.push('<ul>'); list = true; }
      out.push(`<li>${esc(item[1].replace(/\*\*|`|\[|\]\([^)]*\)/g, ''))}</li>`);
      continue;
    }
    if (list) { out.push('</ul>'); list = false; }
    if (head) out.push(`<h4>${esc(head[1].replace(/\*\*|`/g, ''))}</h4>`);
    else if (line && !/^\|/.test(line) && !/^https?:/.test(line)) out.push(`<p>${esc(line.replace(/\*\*|`|\[|\]\([^)]*\)/g, ''))}</p>`);
  }
  if (list) out.push('</ul>');
  return out.join('') || '<p class="muted">ไม่มีรายละเอียด</p>';
}

function setUpdateState(state, title, sub) {
  $('#updCard').dataset.state = state;
  $('#updTitle').textContent = title;
  $('#updSub').textContent = sub;
  const hs = $('#heroStatus');
  hs.dataset.state = state;
  $('#heroStatusText').textContent = title;
}

let lastResult = null;
async function checkUpdates({ quiet = false } = {}) {
  if (!invoke) {
    if (!quiet) showToast('ตรวจสอบรุ่นใหม่ได้ในแอป IngUn Office');
    return;
  }
  const btns = [$('#btnCheckNow'), $('#btnHeroCheck')];
  btns.forEach((b) => (b.disabled = true));
  setUpdateState('busy', 'กำลังตรวจสอบ…', 'กำลังถามรุ่นล่าสุดจากเว็บไซต์ IngUn');
  try {
    const res = await invoke('office_check_updates', { serverUrl: $('#serverUrl').value.trim() });
    lastResult = res;
    const cur = res.current_version || version;
    $('#verCurrent').textContent = `v${cur}`;
    $('#verLatest').textContent = res.latest_version ? `v${res.latest_version}` : '–';
    if (res.has_update) {
      setUpdateState('new', `มีรุ่นใหม่ v${res.latest_version}`, 'ดาวน์โหลดรุ่นใหม่แล้วติดตั้งทับได้เลย ไฟล์งานของคุณไม่หาย');
      $('#btnDownload').hidden = false;
      $('#navUpdateDot').hidden = false;
    } else {
      setUpdateState('ok', 'ใช้รุ่นล่าสุดอยู่แล้ว', `IngUn Office v${cur} เป็นรุ่นล่าสุด`);
      $('#btnDownload').hidden = true;
      $('#navUpdateDot').hidden = true;
    }
    $('#releaseNotes').innerHTML = (res.notes ? `<h4>${esc(res.notes)}</h4>` : '') + notesHtml(res.body);
    const when = new Date();
    localStorage.setItem('ingun.lastCheck', when.toISOString());
    $('#updChecked').textContent = `ตรวจล่าสุด ${when.toLocaleString('th-TH', { dateStyle: 'medium', timeStyle: 'short' })}`;
  } catch (e) {
    setUpdateState('idle', 'ตรวจสอบไม่สำเร็จ', 'เชื่อมต่ออินเทอร์เน็ตแล้วลองอีกครั้ง');
    if (!quiet) showToast(`ตรวจสอบไม่สำเร็จ (${e})`);
  } finally {
    btns.forEach((b) => (b.disabled = false));
  }
}
$('#btnCheckNow').addEventListener('click', () => checkUpdates());
$('#btnHeroCheck').addEventListener('click', () => { go('updates'); checkUpdates(); });
$('#btnDownload').addEventListener('click', () => openSite('#download'));

// ---------------------------------------------------------------- fonts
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

const faces = new Map(); // file -> { face, info }
let fontFiles = [];
let sharedFonts = true;

// On Android the fonts live in this app and are lent, read-only, to Kean, Kid and Kui
// (crates/android/IngUnFonts.kt). Its bridge answers the same questions as the desktop
// commands, in JSON.
const androidFonts = window.IngUnAndroidFonts;
async function fontCall(cmd, args = {}) {
  if (!androidFonts) return invoke(cmd, args);
  const parse = (text) => {
    const v = JSON.parse(text);
    if (v && v.error) throw new Error(v.error);
    return v;
  };
  switch (cmd) {
    case 'office_fonts_place': return { shared: true, android: true };
    case 'suite_fonts_list': return parse(androidFonts.list());
    case 'suite_font_read': return parse(androidFonts.read(args.file)).data;
    case 'office_fonts_add': return parse(androidFonts.add(args.name, args.dataB64)).file;
    case 'office_fonts_remove': parse(androidFonts.remove(args.file)); return null;
    default: return invoke(cmd, args);
  }
}

function b64ToBuf(b64) {
  const bin = atob(b64);
  const buf = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) buf[i] = bin.charCodeAt(i);
  return buf.buffer;
}
function bufToB64(buf) {
  const bytes = new Uint8Array(buf);
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
const isFontBuf = (buf) => {
  if (buf.byteLength < 12) return false;
  const m = new DataView(buf).getUint32(0);
  return [0x00010000, 0x4f54544f, 0x74727565, 0x74746366, 0x774f4646, 0x774f4632].includes(m);
};

async function loadFace(file) {
  if (faces.has(file)) return faces.get(file);
  const buf = b64ToBuf(await fontCall('suite_font_read', { file }));
  const info = readFontInfo(buf, file);
  let face = null;
  try {
    face = new FontFace(`IngUnPreview-${faces.size}`, buf, { weight: info.weight, style: info.style });
    await face.load();
    document.fonts.add(face);
  } catch { face = null; }
  const rec = { face, info };
  faces.set(file, rec);
  return rec;
}

async function refreshFonts() {
  if (!invoke && !androidFonts) { fontFiles = []; return; }
  try {
    const place = await fontCall('office_fonts_place');
    sharedFonts = !!place.shared;
    if (place.android) $('#btnOpenFontFolder').hidden = true;
    fontFiles = sharedFonts ? await fontCall('suite_fonts_list') : [];
  } catch { fontFiles = []; }
  $('#quickFonts').textContent = fontFiles.length ? `นำเข้าไว้ ${fontFiles.length} ไฟล์ ใช้ได้ทั้ง 3 โปรแกรม` : 'นำเข้าครั้งเดียว ใช้ได้ทั้ง 3 โปรแกรม';
}

const SAMPLE = 'ข้าพเจ้าขอรับรองว่าข้อความข้างต้นเป็นความจริง AaBbCc ๑๒๓ 123';
const variantName = (i) => `${i.weight === '700' ? 'หนา' : 'ปกติ'}${i.style === 'italic' ? ' เอียง' : ''}`;
const sizeText = (n) => (n > 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);

async function renderFonts() {
  const list = $('#fontList');
  const noShare = $('#fontsNoShare');
  if (!invoke && !androidFonts) {
    noShare.hidden = false;
    noShare.textContent = 'หน้านี้ใช้ได้ในแอป IngUn Office ที่ติดตั้งในคอมพิวเตอร์ บนเว็บให้นำเข้าแบบอักษรในโปรแกรม IngUn Kean โดยตรง';
    $('#fontDrop').hidden = true;
    list.innerHTML = '';
    return;
  }
  await refreshFonts();
  if (!sharedFonts) {
    noShare.hidden = false;
    noShare.textContent = 'เครื่องนี้ใช้แบบอักษรร่วมกันไม่ได้ ให้นำเข้าในแต่ละโปรแกรมด้วยปุ่ม ＋Aa ข้างช่องชื่อแบบอักษร (เลือกได้หลายไฟล์)';
    $('#fontDrop').hidden = true;
    $('#btnOpenFontFolder').hidden = true;
    list.innerHTML = '';
    return;
  }
  const recs = [];
  for (const f of fontFiles) {
    try { recs.push({ ...f, ...(await loadFace(f.file)) }); } catch { recs.push({ ...f, face: null, info: readFontInfo(new ArrayBuffer(0), f.file) }); }
  }
  const q = $('#fontSearch').value.trim().toLowerCase();
  const fams = new Map();
  recs.filter((r) => !q || r.info.family.toLowerCase().includes(q) || r.file.toLowerCase().includes(q)).forEach((r) => {
    if (!fams.has(r.info.family)) fams.set(r.info.family, []);
    fams.get(r.info.family).push(r);
  });
  $('#fontCount').textContent = fontFiles.length ? `${fams.size} ตระกูล • ${fontFiles.length} ไฟล์` : '';
  if (!fams.size) {
    list.innerHTML = `<div class="empty">${fontFiles.length ? 'ไม่พบแบบอักษรที่ค้นหา' : 'ยังไม่มีแบบอักษรที่นำเข้า ลากไฟล์มาวางด้านบน หรือกดเลือกไฟล์'}</div>`;
    return;
  }
  list.innerHTML = [...fams.entries()].sort((a, b) => a[0].localeCompare(b[0], 'th')).map(([fam, files]) => {
    const main = files.find((f) => f.info.weight !== '700' && f.info.style !== 'italic') || files[0];
    const ff = main.face ? `font-family:'${esc(main.face.family)}';` : '';
    return `<article class="fam">
      <div class="fam-name" style="${ff}">${esc(fam)}</div>
      <div class="fam-sample" style="${ff}">${esc(SAMPLE)}</div>
      <div class="fam-files">${files.sort((a, b) => variantName(a.info).localeCompare(variantName(b.info), 'th')).map((f) => `
        <div class="ff"><span class="tag">${variantName(f.info)}</span><span class="fn" title="${esc(f.file)}">${esc(f.file)}</span><span class="muted">${sizeText(f.size)}</span>
        <button data-del="${esc(f.file)}" title="ลบไฟล์นี้" aria-label="ลบ ${esc(f.file)}"><svg class="i"><use href="#i-trash"/></svg></button></div>`).join('')}
      </div>
    </article>`;
  }).join('');
  list.querySelectorAll('[data-del]').forEach((b) => b.addEventListener('click', async () => {
    const file = b.dataset.del;
    try {
      await fontCall('office_fonts_remove', { file });
      const rec = faces.get(file);
      if (rec?.face) document.fonts.delete(rec.face);
      faces.delete(file);
      showToast(`ลบ ${file} แล้ว`);
      renderFonts();
    } catch (e) { showToast(`${e}`); }
  }));
}

async function importFonts(files) {
  if (!invoke && !androidFonts) return;
  const log = $('#importLog');
  log.hidden = false;
  log.innerHTML = '';
  let ok = 0;
  for (const file of files) {
    const row = document.createElement('div');
    row.textContent = `กำลังนำเข้า ${file.name}…`;
    log.appendChild(row);
    try {
      if (file.size > 40 * 1024 * 1024) throw new Error('ไฟล์ใหญ่เกิน 40 MB');
      const buf = await file.arrayBuffer();
      if (!isFontBuf(buf)) throw new Error('ไม่ใช่ไฟล์แบบอักษร');
      const info = readFontInfo(buf, file.name);
      const stored = await fontCall('office_fonts_add', { name: file.name, dataB64: bufToB64(buf) });
      row.className = 'ok';
      row.textContent = `✓ ${info.family} ${variantName(info)} (${stored})`;
      ok++;
    } catch (e) {
      row.className = 'bad';
      row.textContent = `✗ ${file.name}: ${e.message || e}`;
    }
  }
  if (ok) showToast(`นำเข้าแล้ว ${ok} ไฟล์ เปิด Kean, Kid หรือ Kui ใหม่เพื่อใช้แบบอักษรเหล่านี้`);
  renderFonts();
}

$('#btnPickFonts').addEventListener('click', () => $('#fontInput').click());
$('#fontInput').addEventListener('change', (e) => { importFonts([...e.target.files]); e.target.value = ''; });
const drop = $('#fontDrop');
['dragenter', 'dragover'].forEach((ev) => drop.addEventListener(ev, (e) => { e.preventDefault(); drop.classList.add('over'); }));
['dragleave', 'drop'].forEach((ev) => drop.addEventListener(ev, (e) => { e.preventDefault(); drop.classList.remove('over'); }));
drop.addEventListener('drop', (e) => importFonts([...(e.dataTransfer?.files || [])]));
$('#fontSearch').addEventListener('input', () => renderFonts());
$('#btnOpenFontFolder').addEventListener('click', async () => {
  try { await invoke('office_fonts_open_folder'); } catch (e) { showToast(`${e}`); }
});

// ---------------------------------------------------------------- feedback
$('#reportForm').addEventListener('submit', async (ev) => {
  ev.preventDefault();
  if (!invoke) return showToast('ส่งได้จากแอป IngUn Office');
  const payload = {
    app: $('#repApp').value,
    version,
    category: $('#repCat').value,
    author_name: $('#repName').value.trim(),
    contact_email: $('#repEmail').value.trim() || null,
    title: $('#repTitle').value.trim(),
    message: $('#repMsg').value.trim(),
    os_info: $('#osInfo').textContent || navigator.platform || '',
  };
  $('#repStatus').textContent = 'กำลังส่ง…';
  try {
    await invoke('office_submit_feedback', { serverUrl: $('#serverUrl').value.trim(), payload, publishToBoard: $('#repPublic').checked });
    $('#repStatus').textContent = 'ส่งแล้ว ขอบคุณครับ';
    $('#reportForm').reset();
  } catch (e) {
    $('#repStatus').textContent = 'ส่งไม่สำเร็จ ตรวจสอบอินเทอร์เน็ตแล้วลองอีกครั้ง';
    showToast(`ส่งไม่สำเร็จ: ${e}`);
  }
});

// ---------------------------------------------------------------- start
(async () => {
  await detectApps();
  refreshFonts();
  const last = localStorage.getItem('ingun.lastCheck');
  // Check by itself at most once a day, quietly.
  if (!last || Date.now() - Date.parse(last) > 20 * 3600 * 1000) checkUpdates({ quiet: true });
  else $('#updChecked').textContent = `ตรวจล่าสุด ${new Date(last).toLocaleString('th-TH', { dateStyle: 'medium', timeStyle: 'short' })}`;
})();
