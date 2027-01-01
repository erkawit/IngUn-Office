// ================================================================
// IngUn — printing and "Export PDF", shared by Kean, Kid and Kui (the same file is in
// each app's ui folder).
// ================================================================
// Both print what is on screen, through the webview's own print engine, so Thai text,
// fonts, tables and pictures come out exactly as they show:
//   * Print opens the system's print dialog (pick a printer, pages, copies), as in
//     Microsoft Office. On a computer that is window.print(); on Android it is the
//     phone's print screen (window.IngUnAndroidPrint, crates/android/IngUnPrint.kt).
//   * Export PDF first asks where to save with the system's Save dialog, then the
//     webview prints straight into that file (crates/ingun-desktop). On a phone or in a
//     browser it opens the print screen, where "Save as PDF" asks where to save.
// The app hands over a clean copy of the pages (`build`), which is shown only to the
// printer: on screen nothing changes.
(function () {
  const invoke = window.__TAURI__?.core?.invoke;
  const android = window.IngUnAndroidPrint;
  const PAGE_STYLE = 'ingunPrintPage';
  const ROOT = 'ingunPrintRoot';

  const css = document.createElement('style');
  css.textContent = `
@media screen { #${ROOT} { display: none !important; } }
@media print {
  html, body { height: auto !important; min-height: 0 !important; overflow: visible !important; background: #fff !important; }
  body > *:not(#${ROOT}) { display: none !important; }
  #${ROOT} { display: block !important; --zoom: 1; }
  #${ROOT} * { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
  #${ROOT} .ip-page { break-after: page; page-break-after: always; box-shadow: none !important; margin: 0 !important; transform: none !important; }
  #${ROOT} .ip-page:last-child { break-after: auto; page-break-after: auto; }
}`;
  document.head.appendChild(css);

  /** Length in CSS units ("21cm", "15mm", "860px", "1in") → inches. */
  function inches(v) {
    const m = String(v).trim().match(/^(-?[\d.]+)\s*(cm|mm|in|px|pt)?$/);
    if (!m) return 0;
    const n = parseFloat(m[1]);
    return { cm: n / 2.54, mm: n / 25.4, in: n, px: n / 96, pt: n / 72 }[m[2] || 'px'];
  }

  function setPage(page) {
    let st = document.getElementById(PAGE_STYLE);
    if (!st) {
      st = document.createElement('style');
      st.id = PAGE_STYLE;
      document.head.appendChild(st);
    }
    st.textContent = `@page { size: ${page.width} ${page.height}; margin: ${page.margin || '0'}; }`;
  }

  function unmount() {
    document.getElementById(ROOT)?.remove();
  }

  function mount(node) {
    unmount();
    const root = document.createElement('div');
    root.id = ROOT;
    root.setAttribute('aria-hidden', 'true');
    root.appendChild(node);
    // Copies never take part in editing or in the page's own scripts.
    root.querySelectorAll('[contenteditable]').forEach((el) => el.removeAttribute('contenteditable'));
    root.querySelectorAll('[id]').forEach((el) => el.removeAttribute('id'));
    document.body.appendChild(root);
  }

  const frame = () => new Promise((r) => requestAnimationFrame(() => r()));
  async function settle() {
    try { if (document.fonts?.ready) await document.fonts.ready; } catch { /* print anyway */ }
    const imgs = [...(document.getElementById(ROOT)?.querySelectorAll('img') || [])];
    await Promise.all(imgs.map((i) => (i.complete ? null : new Promise((r) => { i.onload = i.onerror = r; }))));
    await frame();
    await frame();
  }

  const landscape = (page) => inches(page.width) > inches(page.height);

  /**
   * Opens the print dialog.
   * job: { title, page: { width, height, margin }, build: () => Node }
   */
  async function print(job) {
    const node = job.build();
    if (!node) return false;
    setPage(job.page);
    mount(node);
    await settle();
    if (android) {
      // The phone renders the copy while its print screen is open, so it stays in
      // place (hidden on screen) until the next print.
      android.print(job.title || document.title, landscape(job.page));
      return true;
    }
    window.print();
    return true;
  }

  /**
   * Asks where to save, then writes the PDF there. Answers the saved path, `null` when
   * the user cancelled, or 'print' when the print screen was opened instead (phones
   * and browsers, where "Save as PDF" asks where to save).
   */
  async function exportPdf(job) {
    if (android || !invoke) {
      await print(job);
      return 'print';
    }
    const path = await invoke('office_save_dialog', { name: job.title || 'เอกสาร', kind: 'pdf' });
    if (!path) return null;
    const node = job.build();
    if (!node) return null;
    setPage(job.page);
    mount(node);
    try {
      await settle();
      const m = inches(job.page.margin || '0');
      return await invoke('office_print_to_pdf', {
        path,
        page: { widthIn: inches(job.page.width), heightIn: inches(job.page.height), marginIn: m },
      });
    } finally {
      unmount();
    }
  }

  window.addEventListener('afterprint', () => { if (!android) setTimeout(unmount, 300); });
  window.IngUnPrint = { print, exportPdf, unmount, inches };
})();
