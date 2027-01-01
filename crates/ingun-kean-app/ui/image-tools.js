// ================================================================
// IngUn Kean — pictures, as in Microsoft Word
// ================================================================
// Click a picture (the Garuda emblem too) to select it:
//   * eight handles around it resize it: the corners keep its proportions, the sides
//     stretch it across or down;
//   * a floating picture is moved by dragging it; arrow keys nudge it;
//   * the bar under it sets how it sits with the text (Word's "Wrap Text"):
//       ในบรรทัด — in line with the text, like a letter;
//       ชิดสี่เหลี่ยม — square: text flows around it;
//       บนและล่าง — top and bottom: text above and below only, nothing beside it;
//       หลังข้อความ — behind the text;  หน้าข้อความ — in front of the text;
//   * Delete removes it, Esc lets go of it.
// A picture behind the text is picked by clicking on it where there is no text.
// The first time a picture from an opened file is selected, where it was is kept
// (data-o, data-ok), so saving writes the change into the file's own picture.
(function () {
  const $ = (s) => document.querySelector(s);
  const container = () => document.getElementById('pagesContainer');
  const zoom = () => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--zoom')) || 1;
  const toast = (m) => (typeof showToast === 'function' ? showToast(m) : console.log(m));
  const WRAPS = [
    ['inline', 'ในบรรทัด', 'อยู่ในบรรทัดเหมือนตัวอักษร'],
    ['square', 'ชิดสี่เหลี่ยม', 'ข้อความไหลรอบภาพ'],
    ['topbottom', 'บนและล่าง', 'ข้อความอยู่เหนือและใต้ภาพ ไม่อยู่ข้างภาพ'],
    ['behind', 'หลังข้อความ', 'ภาพอยู่ใต้ข้อความ'],
    ['front', 'หน้าข้อความ', 'ภาพอยู่บนข้อความ'],
  ];
  let selected = null;

  // ---------------------------------------------------------------- overlay
  const ui = document.createElement('div');
  ui.className = 'img-ui';
  ui.hidden = true;
  ui.innerHTML = `<div class="img-frame"></div>
    ${['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'].map((h) => `<span class="img-h" data-h="${h}"></span>`).join('')}
    <div class="img-bar" role="toolbar" aria-label="รูปภาพ">
      ${WRAPS.map(([k, t, d]) => `<button data-wrap="${k}" title="${d}">${t}</button>`).join('')}
      <button data-act="reset" title="กลับเป็นสัดส่วนเดิมของภาพ">สัดส่วนเดิม</button>
      <button data-act="delete" class="img-danger" title="ลบรูปภาพ">ลบ</button>
    </div>`;
  document.body.appendChild(ui);
  const frame = ui.querySelector('.img-frame');
  const bar = ui.querySelector('.img-bar');

  const css = document.createElement('style');
  css.textContent = `
.img-ui { position: fixed; left: 0; top: 0; width: 0; height: 0; z-index: 60; pointer-events: none; }
.img-frame { position: fixed; border: 1px solid #2b579a; pointer-events: none; }
.img-h { position: fixed; width: 10px; height: 10px; margin: -5px 0 0 -5px; background: #fff; border: 1px solid #2b579a; border-radius: 2px; pointer-events: auto; touch-action: none; }
.img-h[data-h="nw"], .img-h[data-h="se"] { cursor: nwse-resize; }
.img-h[data-h="ne"], .img-h[data-h="sw"] { cursor: nesw-resize; }
.img-h[data-h="n"], .img-h[data-h="s"] { cursor: ns-resize; }
.img-h[data-h="e"], .img-h[data-h="w"] { cursor: ew-resize; }
.img-bar { position: fixed; display: flex; flex-wrap: wrap; gap: 2px; padding: 3px; background: #fff; border: 1px solid #c8c6c4; border-radius: 8px; box-shadow: 0 4px 14px rgba(0,0,0,.16); pointer-events: auto; max-width: 92vw; }
.img-bar button { border: 0; background: transparent; padding: 5px 9px; border-radius: 6px; font: inherit; font-size: 12.5px; color: #323130; cursor: pointer; white-space: nowrap; }
.img-bar button:hover { background: #eff6fc; }
.img-bar button.on { background: #c7e0f4; color: #1e3f73; font-weight: 600; }
.img-bar .img-danger { color: #a4262c; }
.doc-page-inner img { cursor: default; }
.doc-page-inner img.img-selected { outline: none; }
@media print { .img-ui { display: none !important; } }`;
  document.head.appendChild(css);

  // ---------------------------------------------------------------- helpers
  const isFloat = (img) => img.classList.contains('doc-float-img');
  const wrapOf = (img) => img.dataset.wrap || (isFloat(img) ? (getComputedStyle(img).zIndex === '0' ? 'behind' : 'front') : (img.style.float && img.style.float !== 'none' ? 'square' : img.style.display === 'block' ? 'topbottom' : 'inline'));
  const host = (img) => img.closest('p, h1, h2, h3, li, td, th') || img.closest('.doc-page-inner');

  function remember(img) {
    if (img.dataset.o || img.dataset.img == null) return;
    const x = parseFloat(img.style.left) || 0;
    const y = parseFloat(img.style.top) || 0;
    img.dataset.o = [x, y, img.offsetWidth, img.offsetHeight].map((v) => Math.round(v * 10) / 10).join(',');
    img.dataset.ok = isFloat(img) ? 'float' : 'inline';
  }

  function place() {
    if (!selected || !selected.isConnected) return deselect();
    const r = selected.getBoundingClientRect();
    ui.hidden = false;
    Object.assign(frame.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` });
    const pts = { nw: [0, 0], n: [0.5, 0], ne: [1, 0], e: [1, 0.5], se: [1, 1], s: [0.5, 1], sw: [0, 1], w: [0, 0.5] };
    ui.querySelectorAll('.img-h').forEach((h) => {
      const [fx, fy] = pts[h.dataset.h];
      h.style.left = `${r.left + r.width * fx}px`;
      h.style.top = `${r.top + r.height * fy}px`;
    });
    const below = r.bottom + 10 + 40 < window.innerHeight;
    bar.style.left = `${Math.max(6, Math.min(r.left, window.innerWidth - bar.offsetWidth - 6))}px`;
    bar.style.top = `${below ? r.bottom + 10 : Math.max(6, r.top - bar.offsetHeight - 10)}px`;
    const w = wrapOf(selected);
    bar.querySelectorAll('[data-wrap]').forEach((b) => b.classList.toggle('on', b.dataset.wrap === w));
  }

  function select(img) {
    if (selected && selected !== img) selected.classList.remove('img-selected');
    selected = img;
    remember(img);
    img.classList.add('img-selected');
    window.getSelection()?.removeAllRanges();
    place();
  }

  function deselect() {
    selected?.classList.remove('img-selected');
    selected = null;
    ui.hidden = true;
  }

  function changed() {
    container()?.dispatchEvent(new Event('input', { bubbles: true }));
    if (window.ThaiLayout) ThaiLayout.schedule(120);
    requestAnimationFrame(place);
  }

  // ---------------------------------------------------------------- wrap text
  function setWrap(img, mode) {
    const z = zoom();
    const r = img.getBoundingClientRect();
    const h = host(img);
    const hr = h.getBoundingClientRect();
    const x = (r.left - hr.left) / z;
    const y = (r.top - hr.top) / z;
    // Start from a plain picture.
    img.classList.remove('doc-float-img');
    for (const p of ['position', 'left', 'top', 'zIndex', 'float', 'display', 'margin', 'marginLeft', 'mixBlendMode', 'verticalAlign', 'maxWidth']) img.style[p] = '';
    img.style.width = `${Math.round(r.width / z)}px`;
    img.style.height = `${Math.round(r.height / z)}px`;
    if (mode === 'behind' || mode === 'front') {
      if (getComputedStyle(h).position === 'static') h.style.position = 'relative';
      img.classList.add('doc-float-img');
      img.style.left = `${x.toFixed(1)}px`;
      img.style.top = `${y.toFixed(1)}px`;
      img.style.zIndex = mode === 'behind' ? '0' : '2';
      if (mode === 'front') img.style.mixBlendMode = 'normal';
    } else if (mode === 'square') {
      const left = x + r.width / z / 2 < hr.width / z / 2;
      img.style.float = left ? 'left' : 'right';
      img.style.margin = left ? '2px 12px 6px 0' : '2px 0 6px 12px';
    } else if (mode === 'topbottom') {
      img.style.display = 'block';
      img.style.margin = `4px 0 4px ${Math.max(0, x).toFixed(0)}px`;
    } else {
      img.style.verticalAlign = 'middle';
    }
    img.dataset.wrap = mode;
    // Leaving a floating place: the picture goes where its paragraph's text starts.
    if ((mode === 'inline' || mode === 'square' || mode === 'topbottom') && img.parentElement !== h && h.matches('p, h1, h2, h3, li, td, th')) {
      h.insertBefore(img, h.firstChild);
    }
    changed();
  }

  // ---------------------------------------------------------------- pointer
  function floatAt(x, y) {
    // Pictures in front first, then behind (only where no text is under the pointer).
    const imgs = [...document.querySelectorAll('#pagesContainer img.doc-float-img')];
    const hit = (img) => { const r = img.getBoundingClientRect(); return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom; };
    const front = imgs.filter((i) => getComputedStyle(i).zIndex !== '0' && hit(i)).pop();
    if (front) return front;
    const behind = imgs.filter((i) => getComputedStyle(i).zIndex === '0' && hit(i)).pop();
    if (!behind) return null;
    const cr = document.caretRangeFromPoint?.(x, y);
    if (cr && cr.startContainer.nodeType === 3) {
      const t = cr.startContainer;
      const rg = document.createRange();
      const o = Math.min(cr.startOffset, t.length - 1);
      if (o >= 0 && t.length) {
        rg.setStart(t, o);
        rg.setEnd(t, o + 1);
        const b = rg.getBoundingClientRect();
        if (x >= b.left - 2 && x <= b.right + 2 && y >= b.top && y <= b.bottom) return null; // on text
      }
    }
    return behind;
  }

  function startDrag(ev, img, handle) {
    ev.preventDefault();
    ev.stopPropagation();
    const z = zoom();
    const sx = ev.clientX, sy = ev.clientY;
    const r0 = img.getBoundingClientRect();
    const w0 = r0.width / z, h0 = r0.height / z;
    const l0 = parseFloat(img.style.left) || 0, t0 = parseFloat(img.style.top) || 0;
    const ml0 = parseFloat(img.style.marginLeft) || 0;
    const ratio = h0 > 0 ? w0 / h0 : 1;
    const mode = wrapOf(img);
    let moved = false;
    const onMove = (me) => {
      const dx = (me.clientX - sx) / z, dy = (me.clientY - sy) / z;
      if (Math.abs(dx) + Math.abs(dy) > 2) moved = true;
      if (!moved) return;
      if (handle) {
        let w = w0, h = h0;
        if (handle.includes('e')) w = w0 + dx;
        if (handle.includes('w')) w = w0 - dx;
        if (handle.includes('s')) h = h0 + dy;
        if (handle.includes('n')) h = h0 - dy;
        if (handle.length === 2 && !me.shiftKey) {
          // Corners keep the proportions (Shift lets go of them).
          if (Math.abs(dx) >= Math.abs(dy)) h = w / ratio; else w = h * ratio;
        }
        w = Math.max(12, w);
        h = Math.max(12, h);
        img.style.width = `${Math.round(w)}px`;
        img.style.height = `${Math.round(h)}px`;
        img.style.maxWidth = 'none';
        if (isFloat(img)) {
          if (handle.includes('w')) img.style.left = `${(l0 + (w0 - w)).toFixed(1)}px`;
          if (handle.includes('n')) img.style.top = `${(t0 + (h0 - h)).toFixed(1)}px`;
        }
      } else if (isFloat(img)) {
        img.style.left = `${(l0 + dx).toFixed(1)}px`;
        img.style.top = `${(t0 + dy).toFixed(1)}px`;
      } else if (mode === 'topbottom') {
        img.style.marginLeft = `${Math.max(0, ml0 + dx).toFixed(0)}px`;
      }
      place();
    };
    const onUp = (ue) => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      if (!moved) return;
      if (!handle && mode === 'square') {
        // Square: dropped on the other half of the line, it floats on that side.
        const h = host(img).getBoundingClientRect();
        const left = ue.clientX < h.left + h.width / 2;
        img.style.float = left ? 'left' : 'right';
        img.style.margin = left ? '2px 12px 6px 0' : '2px 0 6px 12px';
      }
      changed();
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  document.addEventListener('pointerdown', (ev) => {
    if (ev.button > 0) return;
    const h = ev.target.closest?.('.img-h');
    if (h && selected) return startDrag(ev, selected, h.dataset.h);
    if (ev.target.closest?.('.img-bar')) return;
    const page = ev.target.closest?.('#pagesContainer');
    if (!page) return;
    let img = ev.target.tagName === 'IMG' && ev.target.closest('.doc-page-inner') ? ev.target : null;
    if (!img) img = floatAt(ev.clientX, ev.clientY);
    if (img) {
      select(img);
      if (isFloat(img) || wrapOf(img) === 'topbottom' || wrapOf(img) === 'square') startDrag(ev, img, null);
      else ev.preventDefault(); // no native drag of an inline picture
      return;
    }
    if (selected) deselect();
  }, true);

  bar.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b || !selected) return;
    if (b.dataset.wrap) { setWrap(selected, b.dataset.wrap); return; }
    if (b.dataset.act === 'delete') { const img = selected; deselect(); img.remove(); changed(); toast('ลบรูปภาพแล้ว'); }
    if (b.dataset.act === 'reset') {
      const img = selected;
      if (img.naturalWidth && img.naturalHeight) {
        const w = img.offsetWidth;
        img.style.height = `${Math.round((w * img.naturalHeight) / img.naturalWidth)}px`;
        changed();
      }
    }
  });

  document.addEventListener('keydown', (e) => {
    if (!selected) return;
    const tag = document.activeElement?.tagName;
    if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;
    if (e.key === 'Escape') { deselect(); return; }
    if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      const img = selected;
      deselect();
      img.remove();
      changed();
      return;
    }
    const step = e.shiftKey ? 10 : 1;
    const d = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (d && isFloat(selected)) {
      e.preventDefault();
      selected.style.left = `${((parseFloat(selected.style.left) || 0) + d[0]).toFixed(1)}px`;
      selected.style.top = `${((parseFloat(selected.style.top) || 0) + d[1]).toFixed(1)}px`;
      changed();
    }
  }, true);

  // Keep the handles on the picture while the page scrolls, zooms or reflows.
  const follow = () => { if (selected) requestAnimationFrame(place); };
  document.getElementById('canvasArea')?.addEventListener('scroll', follow, { passive: true });
  window.addEventListener('resize', follow);
  new MutationObserver(follow).observe(document.documentElement, { attributes: true, attributeFilter: ['style'] });

  window.KeanImages = { select, deselect, setWrap, get selected() { return selected; } };
})();
