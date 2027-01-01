// Touch and Office helpers shared by IngUn Kean, Kid and Kui (the same file is
// in each app's ui folder):
//   * on a narrow screen the page or slide is zoomed to fit the width when it
//     opens or the phone turns, until the user zooms by hand;
//   * two fingers pinch the page, slide or sheet in and out (Ctrl + wheel or a
//     trackpad pinch does the same on a computer);
//   * a double click or double tap on a ribbon tab folds the ribbon away, as in
//     Microsoft Office; a tap on a tab then shows it until the next tap outside.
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

  // Kean scales its pages with a transform from their top-left corner. The page is
  // centred while it fits the window, starts at the left edge once it is wider (so
  // both edges can be scrolled to), and the space the transform leaves below or to
  // the right is taken back, so the scroll area is exactly the zoomed pages.
  function fixPagesSpace() {
    const pages = document.getElementById('pagesContainer');
    const area = document.getElementById('canvasArea');
    if (!pages || !area) return;
    const z = currentZoom();
    // As in Microsoft Word, zoomed out far enough the pages sit side by side, as many
    // to a row as the window holds, instead of one narrow column.
    const sheets = pages.querySelectorAll(':scope > .doc-page');
    let perRow = 1;
    if (sheets.length > 1) {
      const pw = sheets[0].offsetWidth;
      const gap = 20, pad = 48; // .pages-container gap and side padding
      perRow = Math.max(1, Math.min(sheets.length, Math.floor((area.clientWidth / z - pad + gap) / (pw + gap))));
      const width = perRow > 1 ? `${perRow * pw + (perRow - 1) * gap + pad}px` : '';
      if (pages.style.width !== width) pages.style.width = width;
    } else if (pages.style.width) pages.style.width = '';
    pages.classList.toggle('multi-page', perRow > 1);
    const w = pages.offsetWidth;
    const h = pages.offsetHeight;
    const shown = w * z;
    const room = area.clientWidth;
    const left = Math.max(0, Math.round((room - shown) / 2));
    pages.style.marginLeft = `${left}px`;
    pages.style.marginRight = '0';
    pages.style.marginBottom = `${Math.round(h * z - h)}px`;
    // Only scroll sideways when the zoomed page is really wider than the window.
    const wide = shown > room + 1;
    area.style.overflowX = wide ? 'auto' : 'hidden';
    if (!wide) area.scrollLeft = 0;
    if (typeof syncVerticalRuler === 'function') syncVerticalRuler();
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

  // ---- Pinch to zoom -------------------------------------------------------
  const area = document.getElementById('canvasArea') || document.getElementById('slideWrap') || document.getElementById('gridWrap');
  if (area && typeof setZoom === 'function') {
    // The browser keeps one-finger scrolling; two fingers are ours.
    area.style.touchAction = 'pan-x pan-y';
    let pinch = null;
    let pending = null;
    let raf = 0;
    const gap = (t) => Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY);
    const mid = (t) => ({ x: (t[0].clientX + t[1].clientX) / 2, y: (t[0].clientY + t[1].clientY) / 2 });

    // Zoom to `pct` keeping the point under the fingers (or the mouse) in place.
    const zoomAround = (pct, at) => {
      const before = currentZoom();
      setZoom(Math.round(pct));
      const after = currentZoom();
      if (after === before) return;
      const r = area.getBoundingClientRect();
      const cx = at.x - r.left;
      const cy = at.y - r.top;
      const k = after / before;
      area.scrollLeft = (area.scrollLeft + cx) * k - cx;
      area.scrollTop = (area.scrollTop + cy) * k - cy;
      requestAnimationFrame(fixPagesSpace);
    };
    const flush = () => {
      raf = 0;
      if (pending) zoomAround(pending.pct, pending.at);
      pending = null;
    };

    // Kean only moves a transform when zooming, so it follows the fingers live. Kid and
    // Kui draw the sheet or slide again at each zoom, which would remove the element
    // under the fingers and stop the gesture; there the content is stretched with a
    // transform while the fingers move, and drawn at the new zoom when they lift.
    const live = !!document.getElementById('pagesContainer');
    let preview = null;
    const startPreview = (at) => {
      preview = [...area.children].filter((c) => c.offsetParent !== null).map((c) => {
        const r = c.getBoundingClientRect();
        c.style.transformOrigin = `${at.x - r.left}px ${at.y - r.top}px`;
        c.style.willChange = 'transform';
        return c;
      });
    };
    const showPreview = (k) => preview && preview.forEach((c) => { c.style.transform = `scale(${k})`; });
    const endPreview = () => {
      if (!preview) return;
      preview.forEach((c) => { c.style.transform = ''; c.style.transformOrigin = ''; c.style.willChange = ''; });
      preview = null;
    };

    area.addEventListener('touchstart', (e) => {
      if (e.touches.length !== 2) return;
      const at = mid(e.touches);
      pinch = { gap: gap(e.touches) || 1, zoom: currentZoom() * 100, at, pct: currentZoom() * 100 };
      userZoomed = true;
      root.classList.add('pinching');
      if (!live) startPreview(at);
      e.preventDefault();
    }, { passive: false });
    area.addEventListener('touchmove', (e) => {
      if (!pinch || e.touches.length !== 2) return;
      e.preventDefault();
      const pct = Math.max(20, Math.min(300, pinch.zoom * (gap(e.touches) / pinch.gap)));
      pinch.pct = pct;
      if (live) {
        pending = { pct, at: mid(e.touches) };
        if (!raf) raf = requestAnimationFrame(flush);
      } else {
        showPreview(pct / pinch.zoom);
      }
    }, { passive: false });
    const endPinch = (e) => {
      if (!pinch || e.touches.length >= 2) return;
      const done = pinch;
      pinch = null;
      root.classList.remove('pinching');
      if (!live) {
        endPreview();
        zoomAround(done.pct, done.at);
      }
    };
    area.addEventListener('touchend', endPinch);
    area.addEventListener('touchcancel', endPinch);

    area.addEventListener('wheel', (e) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      userZoomed = true;
      pending = { pct: currentZoom() * 100 * Math.exp(-e.deltaY / 600), at: { x: e.clientX, y: e.clientY } };
      if (!raf) raf = requestAnimationFrame(flush);
    }, { passive: false });
  }

  // ---- Fold the ribbon (double click / double tap on a tab, Ctrl+F1) ---------
  const tabs = document.querySelector('.ribbon-tabs');
  const ribbonBody = document.querySelector('.ribbon-body');
  if (tabs && ribbonBody) {
    const KEY = 'ingun.ribbonFolded';
    const folded = () => root.classList.contains('ribbon-folded');
    const setFolded = (on) => {
      root.classList.toggle('ribbon-folded', on);
      root.classList.remove('ribbon-peek');
      pin.textContent = on ? '⌄' : '⌃';
      pin.title = on ? 'ปักหมุดริบบอน (แสดงตลอด)' : 'ยุบริบบอน (ดับเบิลคลิกแท็บก็ได้)';
      try { localStorage.setItem(KEY, on ? '1' : '0'); } catch { /* private mode */ }
      window.dispatchEvent(new Event('resize'));
    };
    const pin = document.createElement('button');
    pin.type = 'button';
    pin.className = 'ribbon-pin';
    pin.addEventListener('click', () => setFolded(!folded()));
    tabs.appendChild(pin);
    // On a phone the tabs scroll sideways under the pin, so give it the bar's own colour.
    for (let n = tabs; n; n = n.parentElement) {
      const bg = getComputedStyle(n).backgroundColor;
      if (bg && bg !== 'transparent' && !/rgba\(.*,\s*0\)$/.test(bg)) { pin.style.backgroundColor = bg; break; }
    }

    let last = { at: 0, tab: null };
    tabs.addEventListener('click', (e) => {
      const tab = e.target.closest('.rtab');
      if (!tab || tab.classList.contains('file-tab')) return;
      const now = Date.now();
      if (last.tab === tab && now - last.at < 450) {
        last = { at: 0, tab: null };
        setFolded(!folded());
        return;
      }
      last = { at: now, tab };
      if (folded()) root.classList.add('ribbon-peek');
    });
    // A folded ribbon that was opened by a tap closes again after a tap elsewhere,
    // but stays open while its own buttons are used.
    document.addEventListener('pointerdown', (e) => {
      if (root.classList.contains('ribbon-peek') && !e.target.closest('.ribbon-tabs, .ribbon-body, dialog, .modal, .dropdown, .popover')) {
        root.classList.remove('ribbon-peek');
      }
    }, true);
    document.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key === 'F1') { e.preventDefault(); setFolded(!folded()); }
    });
    let saved = '0';
    try { saved = localStorage.getItem(KEY) || '0'; } catch { /* private mode */ }
    setFolded(saved === '1');
  }

  // ---- Show the installed version on the start screen (apps only) -----------
  const appApi = window.__TAURI__ && window.__TAURI__.app;
  const startBottom = document.querySelector('.start-nav-bottom');
  if (appApi && appApi.getVersion && startBottom) {
    Promise.all([appApi.getName ? appApi.getName() : Promise.resolve(''), appApi.getVersion()])
      .then(([name, version]) => {
        const tag = document.createElement('div');
        tag.className = 'app-version';
        tag.textContent = `${name || 'IngUn'} v${version}`;
        startBottom.appendChild(tag);
      })
      .catch(() => { /* version not available */ });
  }

  fit();
})();
