// ================================================================
// IngUn — fonts imported in IngUn Office, shared by Kean, Kid and Kui on this computer.
// ================================================================
// IngUn Office keeps imported fonts in one folder of the user's application data. On
// start each app reads them from there (through its own Rust side, never the network)
// and registers them with the CSS Font Loading API, so a document that uses them shows
// with the right letter widths. On Android IngUn Office keeps the fonts and lends them,
// read-only, to the three apps (crates/android/IngUnFonts.kt, window.IngUnAndroidFonts).
// The web has no shared fonts; there each app keeps its own imported fonts.
// On Windows, macOS and Linux the pickers also list every font installed on the computer.
(function () {
  const invoke = window.__TAURI__?.core?.invoke;
  const android = window.IngUnAndroidFonts;
  async function listShared() {
    if (android) {
      try { const v = JSON.parse(android.list()); return Array.isArray(v) ? v : []; } catch { return []; }
    }
    return invoke('suite_fonts_list');
  }
  async function readShared(file) {
    if (android) {
      const v = JSON.parse(android.read(file));
      if (v.error) throw new Error(v.error);
      return v.data;
    }
    return invoke('suite_font_read', { file });
  }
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

  const families = new Set();
  const fonts = [];
  async function load() {
    if ((!invoke && !android) || !window.FontFace || !document.fonts) return fonts;
    let list = [];
    try { list = await listShared(); } catch { return fonts; }
    for (const f of list) {
      try {
        const b64 = await readShared(f.file);
        const bin = atob(b64);
        const buf = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) buf[i] = bin.charCodeAt(i);
        const info = readFontInfo(buf.buffer, f.file);
        const face = new FontFace(info.family, buf.buffer, { weight: info.weight, style: info.style });
        await face.load();
        document.fonts.add(face);
        families.add(info.family);
        fonts.push({ ...info, file: f.file, size: f.size });
        // Offer the family in the app's font picker.
        document.querySelectorAll('select#fontFamily, select#cellFont, select#elFont, select[data-font-picker]').forEach((sel) => {
          if ([...sel.options].some((o) => o.value === info.family)) return;
          const o = document.createElement('option');
          o.value = info.family;
          o.textContent = `${info.family} (IngUn Office)`;
          sel.appendChild(o);
        });
      } catch { /* a broken file is skipped */ }
    }
    if (fonts.length && window.ThaiLayout) ThaiLayout.schedule(80);
    return fonts;
  }
  // On a computer every font installed in Windows, macOS or Linux can be used straight
  // away, as in Microsoft Office: the webview draws them itself, so the pickers only
  // need their names (crates/ingun-desktop reads them from the font files on disk).
  const PICKERS = 'select#fontFamily, select#cellFont, select#elFont, select[data-font-picker]';
  const systemFamilies = [];
  async function loadSystem() {
    if (!invoke || android) return systemFamilies;
    let names = [];
    try { names = await invoke('office_system_fonts'); } catch { return systemFamilies; }
    if (!Array.isArray(names) || !names.length) return systemFamilies;
    systemFamilies.push(...names);
    document.querySelectorAll(PICKERS).forEach((sel) => {
      const have = new Set([...sel.options].map((o) => o.value.toLowerCase()));
      const group = document.createElement('optgroup');
      group.label = 'แบบอักษรในเครื่อง';
      for (const n of names) {
        if (have.has(n.toLowerCase())) continue;
        const o = document.createElement('option');
        o.value = n;
        o.textContent = n;
        group.appendChild(o);
      }
      if (group.children.length) sel.appendChild(group);
    });
    return systemFamilies;
  }

  // Shows a font in a picker even when the list does not have it yet (a font named in
  // an opened file, or one the list is still loading), so the box never goes blank and
  // the name is kept when the file is saved again.
  function pick(sel, name) {
    if (!sel) return;
    if (!name) { sel.selectedIndex = 0; return; }
    const have = [...sel.options].find((o) => o.value.toLowerCase() === String(name).toLowerCase());
    if (!have) {
      let group = sel.querySelector('optgroup[data-in-file]');
      if (!group) {
        group = document.createElement('optgroup');
        group.label = 'แบบอักษรในไฟล์นี้';
        group.dataset.inFile = '1';
        sel.appendChild(group);
      }
      const o = document.createElement('option');
      o.value = name;
      o.textContent = name;
      group.appendChild(o);
    }
    sel.value = have ? have.value : name;
  }

  window.IngUnSharedFonts = { ready: load(), system: loadSystem(), systemFamilies, families, fonts, readFontInfo, pick };
})();
