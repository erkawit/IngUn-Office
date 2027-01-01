// ================================================================
// IngUn Kean — text boxes: select, move, resize, border, layer, delete, insert.
// ================================================================
//  * A text box from a Word file is shown where Word puts it (absolutely placed in
//    the paragraph it is anchored to). Clicking it selects it: a frame with a move
//    handle, a resize handle and a small toolbar appears over it. Its text is edited
//    in place, like any other text.
//  * The frame is drawn in an overlay outside the page, so nothing of it can end up
//    in the saved document. Moves and sizes are divided by the page zoom, so the box
//    follows the finger or mouse at any zoom.
//  * What the user changes is saved back into the same box of the .docx (kean-doc.js
//    sends it, the Rust writer patches only that box). A new box is written as a Word
//    text box too.
(function () {
  const $ = (s) => document.querySelector(s);
  const toast = (m) => (typeof showToast === 'function' ? showToast(m) : console.log(m));
  const CM_PX = 96 / 2.54;
  const BOX = '.doc-float-txbx';
  const editable = (b) => b && (b.dataset.tb != null || b.dataset.new === '1');

  let selected = null;

  // ---------------------------------------------------------------- overlay
  const ui = document.createElement('div');
  ui.className = 'tb-overlay tb-ui';
  ui.hidden = true;
  ui.innerHTML = `
    <div class="tb-frame"></div>
    <button class="tb-move" title="ลากเพื่อย้ายกล่องข้อความ" aria-label="ย้าย">✥</button>
    <button class="tb-resize" title="ลากเพื่อปรับขนาด" aria-label="ปรับขนาด"></button>
    <div class="tb-bar" role="toolbar" aria-label="กล่องข้อความ">
      <button data-act="border" title="เปิดหรือปิดเส้นขอบ">▢ <span>เส้นขอบ</span></button>
      <button data-act="layer" title="วางไว้หน้าหรือหลังข้อความ">⧉ <span class="tb-layer-label">หลังข้อความ</span></button>
      <button data-act="size" title="ตั้งขนาดและตำแหน่งเป็นเซนติเมตร">⤢ <span>ขนาด</span></button>
      <button data-act="delete" class="tb-danger" title="ลบกล่องข้อความ">🗑 <span>ลบ</span></button>
    </div>`;
  document.body.appendChild(ui);
  const frame = ui.querySelector('.tb-frame');
  const moveBtn = ui.querySelector('.tb-move');
  const sizeBtn = ui.querySelector('.tb-resize');
  const bar = ui.querySelector('.tb-bar');

  const scaleOf = (box) => {
    const r = box.getBoundingClientRect();
    return box.offsetWidth ? r.width / box.offsetWidth : 1;
  };

  function place() {
    if (!selected || !selected.isConnected) return deselect();
    const r = selected.getBoundingClientRect();
    if (!r.width && !r.height) return (ui.hidden = true);
    ui.hidden = false;
    Object.assign(frame.style, { left: `${r.left - 2}px`, top: `${r.top - 2}px`, width: `${r.width + 4}px`, height: `${r.height + 4}px` });
    moveBtn.style.left = `${r.left - 30}px`;
    moveBtn.style.top = `${r.top - 30}px`;
    sizeBtn.style.left = `${r.right - 8}px`;
    sizeBtn.style.top = `${r.bottom - 8}px`;
    const barH = 36;
    const below = r.top - barH - 8 < 60;
    bar.style.left = `${Math.max(6, Math.min(r.left, window.innerWidth - bar.offsetWidth - 6))}px`;
    bar.style.top = `${below ? r.bottom + 10 : r.top - barH - 8}px`;
    ui.querySelector('.tb-layer-label').textContent = selected.style.zIndex === '0' ? 'หน้าข้อความ' : 'หลังข้อความ';
    bar.querySelector('[data-act="border"]').classList.toggle('on', selected.style.borderTopStyle === 'solid');
  }

  function select(box) {
    if (selected === box) return place();
    if (selected) selected.classList.remove('tb-selected');
    selected = box;
    box.classList.add('tb-selected');
    place();
  }

  function deselect() {
    if (selected) selected.classList.remove('tb-selected');
    selected = null;
    ui.hidden = true;
  }

  const changed = () => {
    const pages = $('#pagesContainer');
    if (pages) pages.dispatchEvent(new Event('input', { bubbles: true }));
    place();
  };

  // ---------------------------------------------------------------- pick
  document.addEventListener('pointerdown', (e) => {
    if (e.target.closest('.tb-ui') || e.target.closest('.modal')) return;
    const box = e.target.closest(BOX);
    if (box && editable(box)) select(box);
    else if (selected) deselect();
  }, true);
  document.addEventListener('selectionchange', () => {
    const n = document.getSelection()?.anchorNode;
    const el = n && (n.nodeType === 1 ? n : n.parentElement);
    const box = el?.closest?.(BOX);
    if (box && editable(box)) select(box);
  });
  ['scroll', 'resize'].forEach((ev) => window.addEventListener(ev, () => selected && place(), true));
  document.addEventListener('input', () => selected && requestAnimationFrame(place));
  new MutationObserver(() => selected && place()).observe(document.documentElement, { attributes: true, attributeFilter: ['style'] });

  // ---------------------------------------------------------------- drag
  function drag(handle, onMove) {
    handle.addEventListener('pointerdown', (e) => {
      if (!selected) return;
      e.preventDefault();
      e.stopPropagation();
      handle.setPointerCapture(e.pointerId);
      const box = selected;
      const s = scaleOf(box) || 1;
      const start = { x: e.clientX, y: e.clientY, left: parseFloat(box.style.left) || 0, top: parseFloat(box.style.top) || 0, w: box.offsetWidth, h: box.offsetHeight };
      let moved = false;
      const mv = (ev) => {
        moved = true;
        onMove(box, start, (ev.clientX - start.x) / s, (ev.clientY - start.y) / s, ev);
        place();
      };
      const up = () => {
        handle.removeEventListener('pointermove', mv);
        handle.removeEventListener('pointerup', up);
        handle.removeEventListener('pointercancel', up);
        if (moved) changed();
      };
      handle.addEventListener('pointermove', mv);
      handle.addEventListener('pointerup', up);
      handle.addEventListener('pointercancel', up);
    });
  }
  drag(moveBtn, (box, st, dx, dy) => {
    box.style.left = `${Math.round(st.left + dx)}px`;
    box.style.top = `${Math.round(st.top + dy)}px`;
  });
  drag(sizeBtn, (box, st, dx, dy) => {
    box.style.width = `${Math.max(24, Math.round(st.w + dx))}px`;
    box.style.minHeight = `${Math.max(14, Math.round(st.h + dy))}px`;
    box.style.height = '';
    box.dataset.resized = '1';
  });

  // Arrow keys move the selected box while the caret is not inside it (Alt+arrows
  // always do), Shift for bigger steps.
  document.addEventListener('keydown', (e) => {
    if (!selected) return;
    const inText = selected.contains(document.getSelection()?.anchorNode || null);
    const arrows = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
    if (arrows[e.key] && (e.altKey || !inText)) {
      e.preventDefault();
      const step = e.shiftKey ? 10 : 1;
      const [dx, dy] = arrows[e.key];
      selected.style.left = `${(parseFloat(selected.style.left) || 0) + dx * step}px`;
      selected.style.top = `${(parseFloat(selected.style.top) || 0) + dy * step}px`;
      changed();
    } else if (e.key === 'Escape') {
      deselect();
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && !inText) {
      e.preventDefault();
      act('delete');
    }
  });

  // Enter inside a box starts a new line of the box (a new paragraph in Word).
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
    const sel = document.getSelection();
    const n = sel?.anchorNode;
    const el = n && (n.nodeType === 1 ? n : n.parentElement);
    const box = el?.closest?.(BOX);
    if (!box || !editable(box) || !sel.rangeCount) return;
    let line = el.closest('[data-tp], span[style*="display:block"], span[style*="display: block"]');
    if (!line || line === box || !box.contains(line)) return;
    while (line.parentElement !== box) line = line.parentElement;
    e.preventDefault();
    const r = sel.getRangeAt(0);
    r.deleteContents();
    const tail = document.createRange();
    tail.setStart(r.startContainer, r.startOffset);
    tail.setEndAfter(line.lastChild || line);
    const frag = tail.extractContents();
    const next = line.cloneNode(false);
    next.removeAttribute('data-tp');
    next.removeAttribute('data-tsig');
    next.appendChild(frag);
    if (!next.textContent) next.innerHTML = '<br>';
    if (!line.textContent) line.innerHTML = '<br>';
    line.after(next);
    const c = document.createRange();
    c.setStart(next, 0);
    c.collapse(true);
    sel.removeAllRanges();
    sel.addRange(c);
    changed();
  }, true);

  // ---------------------------------------------------------------- actions
  function setBorder(box, on) {
    if (on) Object.assign(box.style, { border: '1px solid #1e293b', background: '#ffffff', padding: '3px 6px' });
    else Object.assign(box.style, { border: '0', background: 'transparent', padding: '0' });
  }

  function act(what) {
    const box = selected;
    if (!box) return;
    if (what === 'border') {
      setBorder(box, box.style.borderTopStyle !== 'solid');
    } else if (what === 'layer') {
      box.style.zIndex = box.style.zIndex === '0' ? '2' : '0';
      toast(box.style.zIndex === '0' ? 'วางกล่องไว้หลังข้อความแล้ว' : 'วางกล่องไว้หน้าข้อความแล้ว');
    } else if (what === 'delete') {
      deselect();
      box.remove();
      toast('ลบกล่องข้อความแล้ว');
      const pages = $('#pagesContainer');
      if (pages) pages.dispatchEvent(new Event('input', { bubbles: true }));
      return;
    } else if (what === 'size') {
      return openSizeDialog(box);
    }
    changed();
  }
  bar.addEventListener('pointerdown', (e) => e.preventDefault()); // keep the caret
  bar.addEventListener('click', (e) => {
    const b = e.target.closest('[data-act]');
    if (b) act(b.dataset.act);
  });

  // ---------------------------------------------------------------- size dialog
  function openSizeDialog(box) {
    const m = $('#tbSizeModal');
    if (!m) return;
    const cm = (px) => (px / CM_PX).toFixed(2);
    $('#tbW').value = cm(box.offsetWidth);
    $('#tbH').value = cm(box.offsetHeight);
    $('#tbX').value = cm(parseFloat(box.style.left) || 0);
    $('#tbY').value = cm(parseFloat(box.style.top) || 0);
    m.hidden = false;
    m._box = box;
  }
  $('#tbSizeApply')?.addEventListener('click', () => {
    const m = $('#tbSizeModal');
    const box = m._box;
    m.hidden = true;
    if (!box?.isConnected) return;
    const px = (id) => Math.round(parseFloat($(id).value) * CM_PX);
    const w = px('#tbW');
    const h = px('#tbH');
    if (w > 10 && (Math.abs(w - box.offsetWidth) > 1 || Math.abs(h - box.offsetHeight) > 1)) {
      box.style.width = `${w}px`;
      box.style.minHeight = `${Math.max(14, h)}px`;
      box.dataset.resized = '1';
    }
    if (!isNaN(px('#tbX'))) box.style.left = `${px('#tbX')}px`;
    if (!isNaN(px('#tbY'))) box.style.top = `${px('#tbY')}px`;
    select(box);
    changed();
  });

  // ---------------------------------------------------------------- insert
  function hostParagraph() {
    const sel = document.getSelection();
    const n = sel?.anchorNode;
    let el = n && (n.nodeType === 1 ? n : n.parentElement);
    if (el?.closest?.(BOX)) el = el.closest(BOX).parentElement;
    const inner = el?.closest?.('.doc-page-inner');
    if (inner && el !== inner && !el.closest('table')) {
      while (el.parentElement && el.parentElement !== inner && !['P', 'H1', 'H2', 'H3', 'DIV', 'LI'].includes(el.tagName)) el = el.parentElement;
      if (el !== inner) return el;
    }
    const first = document.querySelector('#pagesContainer .doc-page-inner');
    if (!first) return null;
    let p = [...first.children].find((c) => c.tagName === 'P');
    if (!p) {
      p = document.createElement('p');
      p.innerHTML = '<br>';
      first.appendChild(p);
    }
    return p;
  }

  function insert() {
    const host = hostParagraph();
    if (!host) return toast('เปิดหรือสร้างเอกสารก่อน แล้วคลิกในย่อหน้าที่จะวางกล่องข้อความ');
    if (getComputedStyle(host).position === 'static') host.classList.add('tb-host');
    const box = document.createElement('span');
    box.className = 'doc-float-txbx';
    box.dataset.new = '1';
    box.style.cssText = 'display:block;left:40px;top:0px;width:240px;min-height:48px;z-index:2;';
    setBorder(box, true);
    const line = document.createElement('span');
    line.style.display = 'block';
    line.textContent = 'พิมพ์ข้อความ';
    box.appendChild(line);
    host.insertBefore(box, host.firstChild);
    select(box);
    const r = document.createRange();
    r.selectNodeContents(line);
    const sel = document.getSelection();
    sel.removeAllRanges();
    sel.addRange(r);
    changed();
    toast('แทรกกล่องข้อความแล้ว ลาก ✥ เพื่อย้าย หรือมุมขวาล่างเพื่อปรับขนาด');
  }

  window.KeanTextBoxes = { insert, select, deselect, act, get selected() { return selected; } };
})();
