// ================================================================
// IngUn — working with files like Microsoft Office, shared by Kean, Kid and Kui (the
// same file is in each app's ui folder).
// ================================================================
//   * Open uses the system's Open dialog and remembers where the file is, so Save
//     writes back to that same file. A new document asks where to save the first
//     time (Save As, also F12).
//   * Closing the window with unsaved changes asks Save / Don't Save / Cancel.
//   * Keyboard shortcuts are matched by the physical key (event.code), so Ctrl+S,
//     Cmd+S and the others work with a Thai keyboard layout too, on Windows, macOS and
//     Linux.
// On a phone or in a browser, where there is no file path, the apps keep their own
// ways of opening and saving.
(function () {
  const T = window.__TAURI__;
  const invoke = T?.core?.invoke;
  const android = !!(window.IngUnAndroidPrint || window.IngUnAndroidFonts) || /android/i.test(navigator.userAgent);
  const desktop = !!invoke && !android;
  const isMac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
  let opened = null;

  function b64ToFile(b64, name) {
    const bin = atob(b64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    return new File([bytes], name);
  }

  const IngUnApp = {
    desktop,
    /** Path of the file being edited, when it has one. */
    path: null,

    /**
     * Opens a file with the system's dialog. Answers a File (with the path kept in
     * IngUnApp.path), or null when cancelled. Only on a computer.
     */
    async open(label, exts) {
      const r = await invoke('office_open_dialog', { label, exts });
      if (!r) return null;
      opened = r.path;
      return b64ToFile(r.data_b64, r.name);
    },

    /**
     * Called when a document is shown: answers the path of the file just opened with
     * open(), once; a new document, a template or a recent one has none (so the first
     * Save asks where).
     */
    takeOpened() {
      const p = opened;
      opened = null;
      return p;
    },

    /**
     * Saves `base64` (the document as a file) back to its file, or asks where the first
     * time and when `saveAs` is set. Answers the path, or null when cancelled.
     */
    async save({ title, kind, base64, saveAs = false }) {
      let path = saveAs ? null : IngUnApp.path;
      if (path && !path.toLowerCase().endsWith(`.${kind}`)) path = null; // e.g. an old .doc
      if (!path) {
        path = await invoke('office_save_dialog', { name: title, kind });
        if (!path) return null;
      }
      const out = await invoke('office_write_file', { path, dataB64: base64 });
      IngUnApp.path = out;
      return out;
    },

    /** File name without folder and extension, for the title box. */
    titleFromPath(p) {
      return String(p || '').split(/[\\/]/).pop().replace(/\.[^.]+$/, '');
    },

    /**
     * Asks before the window closes while there are unsaved changes.
     * opts: { isDirty(): bool, save(): Promise<bool>, name(): string }
     */
    guardClose(opts) {
      const win = T?.window?.getCurrentWindow?.();
      if (!win || android) return;
      let closing = false;
      win.onCloseRequested(async (event) => {
        if (closing || !opts.isDirty()) return;
        event.preventDefault();
        const choice = await askSave(opts.name());
        if (choice === 'cancel') return;
        if (choice === 'save') {
          let ok = false;
          try { ok = await opts.save(); } catch { ok = false; }
          if (!ok) return; // cancelled or failed: stay open
        }
        closing = true;
        await win.destroy();
      });
    },

    /**
     * True when the event is the shortcut: `key` is a letter, digit or an event.code
     * ("KeyS", "Digit0", "Equal", "Minus", "F12"). `mod` means Ctrl (Cmd on a Mac; Ctrl
     * also works there).
     */
    is(e, key, { mod = true, shift = false, alt = false } = {}) {
      const code = key.length === 1 ? (/\d/.test(key) ? `Digit${key}` : `Key${key.toUpperCase()}`) : key;
      const m = e.ctrlKey || e.metaKey;
      return e.code === code && m === mod && !!e.shiftKey === shift && !!e.altKey === alt;
    },
    isMac,
    /** A yes-or-no question in the app's own window (OK / Cancel). Answers true for OK. */
    confirm(title, message, okLabel = 'ตกลง') {
      return new Promise((resolve) => {
        const wrap = document.createElement('div');
        wrap.className = 'ingun-ask';
        wrap.innerHTML = `
          <div class="ingun-ask-box" role="dialog" aria-modal="true">
            <h3></h3><p></p>
            <div class="ingun-ask-btns"><button data-c="ok" class="primary"></button><button data-c="cancel">ยกเลิก</button></div>
          </div>`;
        wrap.querySelector('h3').textContent = title;
        wrap.querySelector('p').textContent = message;
        wrap.querySelector('[data-c="ok"]').textContent = okLabel;
        const done = (c) => { wrap.remove(); document.removeEventListener('keydown', onKey, true); resolve(c === 'ok'); };
        const onKey = (e) => {
          if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); done('cancel'); }
          if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); done('ok'); }
        };
        wrap.addEventListener('click', (e) => { const c = e.target.closest('[data-c]')?.dataset.c; if (c) done(c); });
        document.addEventListener('keydown', onKey, true);
        document.body.appendChild(wrap);
        wrap.querySelector('[data-c="ok"]').focus();
      });
    },
  };

  // ---- Save / Don't Save / Cancel ----------------------------------------------
  function askSave(name) {
    return new Promise((resolve) => {
      const wrap = document.createElement('div');
      wrap.className = 'ingun-ask';
      wrap.innerHTML = `
        <div class="ingun-ask-box" role="dialog" aria-modal="true">
          <h3></h3>
          <p>ถ้าไม่บันทึก การแก้ไขล่าสุดจะหายไป</p>
          <div class="ingun-ask-btns">
            <button data-c="save" class="primary">บันทึก</button>
            <button data-c="discard">ไม่บันทึก</button>
            <button data-c="cancel">ยกเลิก</button>
          </div>
        </div>`;
      wrap.querySelector('h3').textContent = `บันทึกการเปลี่ยนแปลงใน “${name}” ไหม`;
      const done = (c) => { wrap.remove(); document.removeEventListener('keydown', onKey, true); resolve(c); };
      const onKey = (e) => {
        if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); done('cancel'); }
        if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); done('save'); }
      };
      wrap.addEventListener('click', (e) => { const c = e.target.closest('[data-c]')?.dataset.c; if (c) done(c); });
      document.addEventListener('keydown', onKey, true);
      document.body.appendChild(wrap);
      wrap.querySelector('[data-c="save"]').focus();
    });
  }
  const css = document.createElement('style');
  css.textContent = `
.ingun-ask { position: fixed; inset: 0; background: rgba(15,23,42,.38); display: flex; align-items: center; justify-content: center; z-index: 100000; }
.ingun-ask-box { background: #fff; color: #201f1e; border-radius: 10px; padding: 20px 22px 16px; width: min(440px, 92vw); box-shadow: 0 18px 48px rgba(0,0,0,.28); font-size: 14px; }
.ingun-ask-box h3 { margin: 0 0 8px; font-size: 16px; }
.ingun-ask-box p { margin: 0 0 18px; color: #605e5c; }
.ingun-ask-btns { display: flex; justify-content: flex-end; gap: 8px; }
.ingun-ask-btns button { font: inherit; padding: 7px 16px; border-radius: 6px; border: 1px solid #c8c6c4; background: #fff; cursor: pointer; }
.ingun-ask-btns button.primary { background: #2b579a; border-color: #2b579a; color: #fff; }
@media print { .ingun-ask { display: none !important; } }`;
  document.head.appendChild(css);

  window.IngUnApp = IngUnApp;
})();
