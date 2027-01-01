// Phone helpers shared by IngUn Kean, Kid and Kui (the same file is in each
// app's ui folder). On a narrow screen the page or slide is zoomed to fit
// the width when it opens or the phone turns, until the user zooms by hand.
(function () {
  const phone = window.matchMedia('(max-width: 760px)');
  const root = document.documentElement;
  let userZoomed = false;

  ['#zoomRange', '#btnZoomIn', '#btnZoomOut'].forEach((sel) => {
    const el = document.querySelector(sel);
    if (el) el.addEventListener(el.tagName === 'INPUT' ? 'input' : 'click', (e) => { if (e.isTrusted) userZoomed = true; }, true);
  });

  function currentZoom() {
    return parseFloat(getComputedStyle(root).getPropertyValue('--zoom')) || 1;
  }

  // Kean scales its pages with a transform, which leaves the unscaled height
  // behind; pull the space below back up so there is no long empty scroll.
  function fixPagesSpace() {
    const pages = document.getElementById('pagesContainer');
    if (!pages) return;
    pages.style.marginBottom = phone.matches
      ? `${-Math.round(pages.offsetHeight * (1 - currentZoom()))}px`
      : '';
  }

  function fitPercent() {
    const pages = document.getElementById('pagesContainer');
    const area = document.getElementById('canvasArea');
    if (pages && area) return Math.floor(((area.clientWidth - 8) / pages.offsetWidth) * 100);
    const wrap = document.getElementById('slideWrap');
    if (wrap) return Math.floor(((wrap.clientWidth - 16) / 860) * 100);
    return null; // IngUn Kid keeps its sheet at 100%.
  }

  function fit() {
    root.classList.toggle('is-phone', phone.matches);
    const shell = document.getElementById('editorShell');
    if (!phone.matches || !shell || shell.hidden || typeof setZoom !== 'function') { fixPagesSpace(); return; }
    if (!userZoomed) {
      const pct = fitPercent();
      if (pct) setZoom(Math.max(25, Math.min(100, pct)));
    }
    requestAnimationFrame(fixPagesSpace);
  }

  let timer;
  const later = () => { clearTimeout(timer); timer = setTimeout(fit, 120); };
  window.addEventListener('resize', later);
  window.addEventListener('orientationchange', later);
  if (phone.addEventListener) phone.addEventListener('change', later);

  const shell = document.getElementById('editorShell');
  if (shell) new MutationObserver(() => { if (!shell.hidden) { userZoomed = false; later(); } })
    .observe(shell, { attributes: true, attributeFilter: ['hidden'] });
  new MutationObserver(() => requestAnimationFrame(fixPagesSpace))
    .observe(root, { attributes: true, attributeFilter: ['style'] });
  const pages = document.getElementById('pagesContainer');
  if (pages && window.ResizeObserver) new ResizeObserver(() => fixPagesSpace()).observe(pages);

  fit();
})();
