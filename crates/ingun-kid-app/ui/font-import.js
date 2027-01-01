// ================================================================
// IngUn Kid / Kui — import fonts from files and manage them (as in IngUn Kean).
// ================================================================
// A .ttf / .otf / .woff / .woff2 file is read on this device (its real family name
// comes from the font's own name table), kept in this device's IndexedDB and
// registered with the CSS Font Loading API. Nothing is downloaded or sent anywhere.
// The store is the one IngUn Kean uses, so on the web the three apps share it.
// Needs suite-fonts.js (readFontInfo, fonts shared by IngUn Office).
(function () {
  const picker = document.querySelector('#cellFont, #elFont');
  if (!picker || !window.FontFace || !document.fonts) return;
  const toast = (m) => (typeof showToast === 'function' ? showToast(m) : console.log(m));
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const readInfo = (buf, name) => window.IngUnSharedFonts.readFontInfo(buf, name);
  const DB = 'ingun-kean-fonts';
  const STORE = 'fonts';

  const openDb = () => new Promise((res, rej) => {
    const q = indexedDB.open(DB, 1);
    q.onupgradeneeded = () => q.result.createObjectStore(STORE, { keyPath: 'id' });
    q.onsuccess = () => res(q.result);
    q.onerror = () => rej(q.error);
  });
  const tx = async (mode, fn) => {
    const db = await openDb();
    return new Promise((res, rej) => {
      const t = db.transaction(STORE, mode);
      const out = fn(t.objectStore(STORE));
      t.oncomplete = () => res(out && 'result' in out ? out.result : undefined);
      t.onerror = () => rej(t.error);
    });
  };
  const dbAll = () => tx('readonly', (s) => s.getAll());
  const dbPut = (r) => tx('readwrite', (s) => s.put(r));
  const dbDel = (id) => tx('readwrite', (s) => s.delete(id));

  const loaded = new Map();
  function addOption(family) {
    if ([...picker.options].some((o) => o.value === family)) return;
    const o = document.createElement('option');
    o.value = family;
    o.textContent = `${family} (นำเข้า)`;
    picker.appendChild(o);
  }
  async function register(rec) {
    if (loaded.has(rec.id)) return;
    const face = new FontFace(rec.family, rec.data, { weight: rec.weight, style: rec.style });
    await face.load();
    document.fonts.add(face);
    loaded.set(rec.id, face);
    addOption(rec.family);
  }

  async function importFiles(files) {
    let ok = 0;
    for (const f of files) {
      try {
        if (f.size > 30 * 1024 * 1024) throw new Error('ใหญ่เกิน 30 MB');
        const data = await f.arrayBuffer();
        const m = data.byteLength >= 4 ? new DataView(data).getUint32(0) : 0;
        if (![0x00010000, 0x4f54544f, 0x74727565, 0x774f4646, 0x774f4632].includes(m)) throw new Error('ไม่ใช่ไฟล์แบบอักษร');
        const info = readInfo(data, f.name);
        const rec = { id: `${info.family}|${info.weight}|${info.style}`, ...info, fileName: f.name, size: f.size, data, added: Date.now() };
        const old = loaded.get(rec.id);
        if (old) { document.fonts.delete(old); loaded.delete(rec.id); }
        await register(rec);
        await dbPut(rec).catch(() => toast('ใช้แบบอักษรได้ในรอบนี้ แต่เครื่องนี้ไม่ให้เก็บไว้ใช้ครั้งหน้า'));
        ok++;
      } catch (e) {
        toast(`${f.name}: ${e.message || e}`);
      }
    }
    if (ok) {
      toast(`นำเข้าแบบอักษรแล้ว ${ok} ไฟล์`);
      if (typeof renderGrid === 'function') renderGrid();
      if (typeof render === 'function') render();
    }
    renderManager();
  }

  // ---- buttons beside the font picker
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = '*/*'; // Android lists font files only under "all files"
  input.multiple = true;
  input.hidden = true;
  input.addEventListener('change', () => { importFiles([...input.files]); input.value = ''; });
  const mk = (txt, title) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'rbtn-sm fi-btn';
    b.textContent = txt;
    b.title = title;
    return b;
  };
  const bImport = mk('＋Aa', 'นำเข้าแบบอักษรจากไฟล์ (เลือกได้หลายไฟล์)');
  const bManage = mk('Aa ▾', 'จัดการแบบอักษร');
  bImport.addEventListener('click', () => input.click());
  bManage.addEventListener('click', () => { modal.hidden = false; renderManager(); });
  picker.after(bImport, bManage, input);

  // ---- manager dialog
  const modal = document.createElement('div');
  modal.className = 'modal fi-modal';
  modal.hidden = true;
  modal.innerHTML = `<div class="modal-box wide"><div class="modal-head"><h3>แบบอักษร</h3><button class="pane-close" type="button" data-fi-close>✕</button></div>
    <div class="modal-body"><div class="fi-body"></div><div class="modal-actions"><button class="btn primary" type="button" data-fi-add>＋ นำเข้าแบบอักษร</button></div></div></div>`;
  document.body.appendChild(modal);
  modal.querySelector('[data-fi-close]').addEventListener('click', () => (modal.hidden = true));
  modal.addEventListener('click', (e) => { if (e.target === modal) modal.hidden = true; });
  modal.querySelector('[data-fi-add]').addEventListener('click', () => input.click());

  async function renderManager() {
    const body = modal.querySelector('.fi-body');
    let recs = [];
    try { recs = await dbAll(); } catch { /* none */ }
    const shared = window.IngUnSharedFonts ? await window.IngUnSharedFonts.ready : [];
    const row = (fam, w, s, note, del) => `<li><span style="font-family:'${esc(fam)}',sans-serif;font-weight:${w};font-style:${s};font-size:16px">${esc(fam)}</span><small>${note}</small>${del ? `<button class="fi-btn" type="button" data-fi-del="${esc(del)}">ลบ</button>` : ''}</li>`;
    body.innerHTML = `<p class="fi-hint">แบบอักษรที่ไม่มีในเครื่องจะแสดงด้วยแบบอักษรอื่น นำเข้าไฟล์ตัวเดียวกับที่ใช้ในไฟล์ต้นฉบับ (ปกติ หนา เอียง) เพื่อให้แสดงตรงกัน ไฟล์เก็บไว้ในเครื่องนี้เท่านั้น</p>
      <h4>นำเข้าไว้ในเครื่องนี้</h4><ul class="fi-list">${recs.length ? recs.map((r) => row(r.family, r.weight, r.style, `${r.weight === '700' ? 'หนา' : 'ปกติ'}${r.style === 'italic' ? ' เอียง' : ''} • ${esc(r.fileName)}`, r.id)).join('') : '<li>ยังไม่มี</li>'}</ul>
      ${shared.length ? `<h4>จาก IngUn Office</h4><ul class="fi-list">${shared.map((r) => row(r.family, r.weight, r.style, 'จัดการได้ในแอป IngUn Office', null)).join('')}</ul>` : ''}`;
    body.querySelectorAll('[data-fi-del]').forEach((b) => b.addEventListener('click', async () => {
      const id = b.dataset.fiDel;
      const face = loaded.get(id);
      if (face) { document.fonts.delete(face); loaded.delete(id); }
      await dbDel(id).catch(() => null);
      renderManager();
    }));
  }

  const css = document.createElement('style');
  css.textContent = `.fi-btn{margin-left:4px;font:600 12px inherit;padding:3px 7px;border:1px solid #d2d0ce;background:#fff;border-radius:4px;cursor:pointer;color:#323130}.fi-hint{margin:0 0 8px;color:#605e5c;font-size:12.5px}
  .fi-modal h4{margin:10px 0 6px;font-size:13px}.fi-list{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:6px}
  .fi-list li{display:flex;align-items:center;gap:10px;padding:6px 8px;border:1px solid #edebe9;border-radius:6px}.fi-list li small{color:#605e5c;flex:1}`;
  document.head.appendChild(css);

  dbAll().then((recs) => Promise.all(recs.map((r) => register(r).catch(() => null)))).catch(() => null);
  window.IngUnFontImport = { importFiles };
})();
