// The installer's screens. The app's Rust side (crates/ingun-setup) does the
// work; this page shows it. Opened in a plain browser it runs a preview.
(() => {
  'use strict';

  const TEXT = {
    th: {
      install: 'ติดตั้ง', update: 'อัปเดต', options: 'ตัวเลือก', back: 'กลับ', where: 'ติดตั้งไว้ที่', change: 'เปลี่ยน',
      shortcut: 'วางทางลัดไว้บนเดสก์ท็อป', forMe: 'ติดตั้งสำหรับบัญชีของคุณ ไม่ต้องใช้สิทธิ์ผู้ดูแลเครื่อง',
      installing: 'กำลังติดตั้ง…', updating: 'กำลังอัปเดต…', ready: 'พร้อมใช้งานแล้ว',
      readyInfo: 'ติดตั้ง {name} เรียบร้อย เริ่มใช้งานได้เลย', updatedInfo: 'อัปเดต {name} เป็นเวอร์ชัน {version} เรียบร้อย',
      launch: 'เปิด {name}', close: 'ปิด', failed: 'ติดตั้งไม่สำเร็จ', retry: 'ลองอีกครั้ง', minimize: 'ย่อหน้าต่าง',
      macWhere: 'จะติดตั้งไว้ในโฟลเดอร์ Applications',
    },
    en: {
      install: 'Install', update: 'Update', options: 'Options', back: 'Back', where: 'Install in', change: 'Change',
      shortcut: 'Put a shortcut on the desktop', forMe: 'Installs for your account, without administrator rights.',
      installing: 'Installing…', updating: 'Updating…', ready: 'Ready to use',
      readyInfo: '{name} is installed. You can start right away.', updatedInfo: '{name} is updated to version {version}.',
      launch: 'Open {name}', close: 'Close', failed: 'The installation did not finish', retry: 'Try again', minimize: 'Minimize',
      macWhere: 'It goes in your Applications folder.',
    },
  };

  // What each app is, and the four things the right side shows it doing.
  const APPS = {
    kean: {
      th: ['โปรแกรมเอกสารภาษาไทย', 'เขียนเอกสารภาษาไทยได้สวย ตัดคำถูกต้อง จัดกระจายแบบไทย และเปิดไฟล์ Word ได้ทันที', [
        ['ตัดคำไทยถูกต้อง', 'ขึ้นบรรทัดใหม่ตรงรอยต่อคำ ไม่ตัดกลางคำ'],
        ['จัดกระจายแบบไทย', 'ข้อความเต็มบรรทัด สวยเหมือนหนังสือราชการ'],
        ['เปิดและบันทึกไฟล์ Word', 'ใช้ไฟล์ .docx ร่วมกับ Microsoft Word ได้เลย'],
        ['กล่องข้อความและตาราง', 'ลาก ย่อขยาย และจัดวางได้อย่างอิสระ'],
      ]],
      en: ['Thai document editor', 'Beautiful Thai documents with correct word breaks, Thai distributed alignment and Word files that open at once.', [
        ['Correct Thai word breaks', 'Lines break between words, never inside one.'],
        ['Thai distributed alignment', 'Full lines, as neat as official letters.'],
        ['Opens and saves Word files', 'Share .docx files with Microsoft Word.'],
        ['Text boxes and tables', 'Drag, resize and place them freely.'],
      ]],
      icons: ['wrap', 'justify', 'file', 'box'], scenes: ['wrap', 'justify', 'docx', 'box'],
    },
    kid: {
      th: ['โปรแกรมตารางคำนวณและฐานข้อมูล', 'ทำตาราง คิดเลข เรียงข้อมูล และค้นฐานข้อมูลภาษาไทย ในหน้าต่างเดียว', [
        ['สูตรคำนวณครบ', 'SUM, IF, VLOOKUP และสูตรอื่นๆ อีกมาก'],
        ['เรียงลำดับข้อมูล', 'เรียงตัวเลขหรือตัวอักษรไทยได้ในคลิกเดียว'],
        ['เปิดและบันทึกไฟล์ Excel', 'ใช้ไฟล์ .xlsx ร่วมกับ Microsoft Excel ได้เลย'],
        ['ฐานข้อมูลในตัว', 'ค้นข้อมูลในตารางด้วยคำสั่ง SQL'],
      ]],
      en: ['Spreadsheets and databases', 'Tables, sums, sorting and a database for Thai data, in one window.', [
        ['All the formulas', 'SUM, IF, VLOOKUP and many more.'],
        ['Sort your data', 'Numbers or Thai text, in one click.'],
        ['Opens and saves Excel files', 'Share .xlsx files with Microsoft Excel.'],
        ['A built-in database', 'Query your tables with SQL.'],
      ]],
      icons: ['sum', 'sort', 'grid', 'db'], scenes: ['sum', 'sort', 'xlsx', 'db'],
    },
    kui: {
      th: ['สไลด์ ออกแบบ และแก้ไข PDF', 'ทำสไลด์นำเสนอ ออกแบบงาน และแก้ข้อความในไฟล์ PDF ได้ครบในโปรแกรมเดียว', [
        ['สไลด์สวยจากแม่แบบ', 'เริ่มจากแม่แบบ แล้วแก้ได้ตามใจ'],
        ['แก้ไขข้อความใน PDF', 'ดึงข้อความจาก PDF มาแก้ แล้วบันทึกเป็นไฟล์ใหม่'],
        ['นำเสนอเต็มจอ', 'กด F5 แล้วเริ่มนำเสนอได้ทันที'],
        ['เปิด PowerPoint ส่งออก PDF', 'เปิดไฟล์ .pptx และบันทึกสไลด์เป็น PDF'],
      ]],
      en: ['Slides, design and PDF editing', 'Presentations, designs and PDF text editing, all in one app.', [
        ['Slides from templates', 'Start from a template and make it yours.'],
        ['Edit text in PDFs', 'Pull the text out, edit it, save a new PDF.'],
        ['Full-screen shows', 'Press F5 and present.'],
        ['PowerPoint in, PDF out', 'Open .pptx files and save slides as PDF.'],
      ]],
      icons: ['slides', 'pen', 'play', 'file'], scenes: ['slides', 'pdf', 'present', 'pptx'],
    },
    office: {
      th: ['ศูนย์รวมโปรแกรม IngUn', 'ติดตั้ง เปิด และอัปเดตโปรแกรม IngUn ทุกตัว พร้อมฟอนต์และคู่มือในที่เดียว', [
        ['รวมทุกโปรแกรม', 'เปิด Kean, Kid และ Kui ได้จากที่เดียว'],
        ['ตรวจสอบอัปเดต', 'รู้ทันทีเมื่อมีเวอร์ชันใหม่'],
        ['ฟอนต์ใช้ร่วมกัน', 'นำเข้าครั้งเดียว ใช้ได้ทุกโปรแกรม'],
        ['คู่มือและแจ้งปัญหา', 'อ่านคู่มือ หรือส่งความเห็นถึงทีมงาน'],
      ]],
      en: ['The IngUn app center', 'Install, open and update every IngUn app, with shared fonts and manuals in one place.', [
        ['Every app in one place', 'Open Kean, Kid and Kui from here.'],
        ['Update checks', 'Know as soon as a new version is out.'],
        ['Shared fonts', 'Add a font once, use it in every app.'],
        ['Manuals and feedback', 'Read the manuals or write to the team.'],
      ]],
      icons: ['apps', 'refresh', 'font', 'book'], scenes: ['apps', 'update', 'fonts', 'help'],
    },
  };

  const ICON = {
    wrap: '<path d="M4 6h16M4 12h12a3 3 0 0 1 0 6h-4m2-2-2 2 2 2M4 18h4"/>',
    justify: '<path d="M4 6h16M4 10h16M4 14h16M4 18h10"/>',
    file: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M9 13h6M9 17h4"/>',
    box: '<rect x="5" y="5" width="14" height="14" rx="1"/><path d="M3 3h3v3H3zM18 18h3v3h-3zM9 10h6M9 14h4"/>',
    sum: '<path d="M17 5H7l6 7-6 7h10"/>',
    sort: '<path d="M7 4v16m0 0-3-3m3 3 3-3M15 6h5M15 11h4M15 16h3"/>',
    grid: '<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M4 10h16M4 15h16M10 4v16"/>',
    db: '<ellipse cx="12" cy="6" rx="7" ry="3"/><path d="M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6M5 12c0 1.7 3.1 3 7 3s7-1.3 7-3"/>',
    slides: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M12 16v4M8 20h8M7 8h6M7 11h4"/>',
    pen: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h4"/><path d="M14 3v5h5v3M19.5 14.5l-5 5-3 1 1-3 5-5z"/>',
    play: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="m10 8 5 2.5-5 2.5zM8 21h8"/>',
    apps: '<rect x="4" y="4" width="7" height="7" rx="2"/><rect x="13" y="4" width="7" height="7" rx="2"/><rect x="4" y="13" width="7" height="7" rx="2"/><rect x="13" y="13" width="7" height="7" rx="2"/>',
    refresh: '<path d="M20 11a8 8 0 0 0-14.5-4.5L4 8m0-4v4h4M4 13a8 8 0 0 0 14.5 4.5L20 16m0 4v-4h-4"/>',
    font: '<path d="M4 19 9 5l5 14M6 14h6M15 19v-6a2.5 2.5 0 0 1 5 0v6m-5-3h5"/>',
    book: '<path d="M4 5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2zM4 19V5M8 7h7M8 11h5"/>',
  };

  const q0 = new URLSearchParams(location.search).get('lang');
  const lang = q0 === 'en' || q0 === 'th' ? q0 : (navigator.language || 'th').toLowerCase().startsWith('th') ? 'th' : 'en';
  const $ = (id) => document.getElementById(id);
  const q = new URLSearchParams(location.search);
  let info = null;
  let say = (k) => TEXT[lang][k] || TEXT.en[k] || k;
  const fill = (s) => s.replace('{name}', info.name).replace('{version}', info.version);

  // ---- the bridge to the Rust side, or a preview in a plain browser
  const tauri = window.__TAURI__;
  const listeners = [];
  const invoke = tauri ? tauri.core.invoke : async (cmd, args) => {
    const app = q.get('app') || 'kean';
    const name = 'IngUn ' + app[0].toUpperCase() + app.slice(1);
    if (cmd === 'setup_info') return { app, name, version: '0.1.6', platform: q.get('mac') ? 'mac' : 'preview', dir: 'C:\\Users\\ingun\\AppData\\Local\\' + name, updating: q.get('update') === '1', hasOptions: !q.get('mac') };
    if (cmd === 'setup_install') {
      for (let i = 0; i <= 100; i += 2) { listeners.forEach((f) => f({ payload: i / 100 })); await new Promise((r) => setTimeout(r, 40)); if (q.get('fail') && i === 64) throw 'ดิสก์เต็ม'; }
      return args.dir;
    }
    if (cmd === 'setup_pick_folder') return 'D:\\Programs';
    return null;
  };
  const listen = tauri ? tauri.event.listen : async (_, f) => listeners.push(f);

  // ---- the moving pictures
  const ease = (x) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
  const part = (t, a, b) => ease(Math.min(1, Math.max(0, (t - a) / (b - a))));
  const lerp = (a, b, p) => a + (b - a) * p;
  const el = (parent, cls, style, html) => {
    const e = document.createElement('div');
    if (cls) e.className = cls;
    if (style) Object.assign(e.style, style);
    if (html != null) e.innerHTML = html;
    parent.appendChild(e);
    return e;
  };
  const px = (n) => n + 'px';
  const show = (e, p, dy = 10) => { e.style.opacity = p; e.style.transform = `translateY(${(1 - p) * dy}px)`; };
  const CURSOR = '<svg class="cursor" viewBox="0 0 18 18"><path d="M3 2v13l3.5-3.2 2.4 5 2.2-1-2.4-5H14z"/></svg>';
  let seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);

  // A page with a toolbar; `lines` of grey text bars below it.
  function page(root, lines = 0, opts = {}) {
    const pg = el(root, 'page', { left: '12px', right: '12px', top: px(opts.top ?? 12), bottom: '12px' });
    if (opts.tool !== false) el(pg, 'tool', null, '<i class="c"></i><i></i><i></i><i></i><em>' + (opts.label || '') + '</em>');
    for (let i = 0; i < lines; i++) {
      const l = el(pg, 'line', { top: px(44 + i * 16), left: '18px', right: px(18 + (i % 4 === 3 ? 90 : rnd() * 30)) });
      el(l, 'pill', { width: '100%' });
    }
    return pg;
  }

  // A file that flies in, then opens as the app's own window.
  function fileScene(root, ext, fname, build, saved) {
    const body = el(root, 'sc', { opacity: 0 });
    build(body);
    const chip = el(root, 'chip', { left: '50%', top: '50%' }, `<span class="ext">${ext.toUpperCase()}</span><span>${fname}<small>${lang === 'th' ? 'เปิดด้วยดับเบิลคลิก' : 'Double-click to open'}</small></span>`);
    const badge = el(root, 'badge', { right: '14px', bottom: '14px' }, saved);
    return (t) => {
      const fly = part(t, 0, 0.25), open = part(t, 0.32, 0.5);
      chip.style.transform = `translate(-50%, ${lerp(80, -50, fly)}%) scale(${lerp(1, 0.6, open)})`;
      chip.style.opacity = Math.min(fly * 2, 1 - open);
      body.style.opacity = open;
      body.style.transform = `scale(${lerp(0.94, 1, open)})`;
      show(badge, part(t, 0.72, 0.82));
    };
  }

  const SCENES = {
    wrap(root) {
      const pg = page(root, 0, { label: 'TH Sarabun New' });
      const box = el(pg, 'words', { position: 'absolute', left: '18px', right: '18px', top: '40px' });
      const words = lang === 'th'
        ? 'ภาษาไทย|เขียน|ติด|กัน|โดย|ไม่|เว้น|วรรค|โปรแกรม|จึง|ต้อง|รู้|ว่า|แต่ละ|คำ|เริ่ม|และ|จบ|ตรง|ไหน|จะ|ได้|ขึ้น|บรรทัด|ใหม่|ถูก|ที่|ไม่|ตัด|กลาง|คำ|แม้|ข้อความ|จะ|ยาว|แค่|ไหน|ก็|อ่าน|ง่าย|สบาย|ตา'.split('|')
        : 'Thai|is|written|without|spaces|between|words,|so|the|app|has|to|know|where|each|word|starts|and|ends|to|break|lines|in|the|right|place|and|never|in|the|middle|of|a|word.'.split('|');
      const spans = words.map((w) => { const s = document.createElement('s'); s.textContent = w; if (lang !== 'th') s.style.marginRight = '0.28em'; box.appendChild(s); return s; });
      const caret = document.createElement('span'); caret.className = 'caret';
      const badge = el(root, 'badge', { right: '24px', bottom: '24px' }, lang === 'th' ? 'ตัดคำถูกต้อง ✓' : 'Right breaks ✓');
      return (t) => {
        const n = Math.round(part(t, 0.02, 0.6) * words.length);
        spans.forEach((s, i) => { s.style.display = i < n ? '' : 'none'; s.style.setProperty('--m', part(t, 0.66 + i * 0.002, 0.8)); });
        if (n) spans[n - 1].after(caret); else box.prepend(caret);
        show(badge, part(t, 0.78, 0.86));
      };
    },
    justify(root) {
      const pg = page(root, 0, { label: lang === 'th' ? 'กระจายแบบไทย' : 'Thai distributed' });
      const W = 336, rows = [];
      for (let r = 0; r < 9; r++) {
        const line = el(pg, 'line', { top: px(46 + r * 20), left: '24px', width: px(W) });
        const count = 5 + Math.floor(rnd() * 4), pills = [];
        let sum = 0;
        for (let i = 0; i < count; i++) { const w = 16 + rnd() * 34; sum += w; pills.push(el(line, 'pill' + (r === 0 ? ' c' : ''), { width: px(w) })); }
        if (sum + 5 * (count - 1) > W) { const k = (W - 5 * (count - 1)) / sum * 0.86; pills.forEach((p) => (p.style.width = px(parseFloat(p.style.width) * k))); sum *= k; }
        rows.push({ pills, sum, last: r === 8 || r === 3 });
      }
      const badge = el(root, 'badge', { right: '24px', bottom: '24px' });
      return (t) => {
        const p = part(t, 0.22, 0.55) * (1 - part(t, 0.93, 1));
        rows.forEach((r) => {
          const gap = r.last ? 5 : lerp(5, (W - r.sum) / (r.pills.length - 1), p);
          r.pills.forEach((e, i) => (e.style.marginLeft = i ? px(gap) : '0'));
        });
        badge.textContent = p > 0.5 ? (lang === 'th' ? 'กระจายแบบไทย' : 'Thai distributed') : (lang === 'th' ? 'ชิดซ้าย' : 'Left aligned');
        show(badge, 1);
      };
    },
    docx(root) {
      return fileScene(root, 'docx', lang === 'th' ? 'รายงานประจำเดือน.docx' : 'Monthly report.docx', (b) => { const pg = page(b, 11, { label: '.docx' }); pg.style.inset = '0'; },
        lang === 'th' ? 'บันทึกเป็น .docx แล้ว ✓' : 'Saved as .docx ✓');
    },
    box(root) {
      const pg = page(root, 4, { label: lang === 'th' ? 'กล่องข้อความ' : 'Text box' });
      const g = el(pg, 'grid', { left: '18px', top: '116px', gridTemplateColumns: '90px 70px 70px' });
      (lang === 'th' ? ['รายการ', 'จำนวน', 'ราคา', 'กระดาษ', '12', '240', 'หมึก', '3', '450'] : ['Item', 'Qty', 'Price', 'Paper', '12', '240', 'Ink', '3', '450'])
        .forEach((v, i) => el(g, (i < 3 ? 'h' : '') + (i % 3 && i > 2 ? ' n' : ''), null, v));
      const tb = el(pg, 'handles', null, lang === 'th' ? 'กล่องข้อความ<br>ลากวางได้ทุกที่' : 'A text box<br>you can drag');
      const cur = el(pg, null, { position: 'absolute', inset: '0', pointerEvents: 'none' }, CURSOR).firstChild;
      return (t) => {
        const m = part(t, 0.15, 0.55), s = part(t, 0.62, 0.82);
        const x = lerp(210, 250, m) , y = lerp(150, 40, m);
        tb.style.left = px(x); tb.style.top = px(y); tb.style.width = px(lerp(112, 140, s));
        cur.style.left = px(x + lerp(40, tb.offsetWidth - 4, s)); cur.style.top = px(y + lerp(18, tb.offsetHeight - 4, s));
      };
    },
    sum(root) {
      const fx = el(root, 'fx', null, '<b>fx</b><span></span>');
      const g = el(root, 'grid', { left: '12px', right: '12px', top: '46px', gridTemplateColumns: '28px 1fr 96px' });
      const rows = lang === 'th' ? [['', 'สินค้า', 'ยอดขาย'], ['2', 'ข้าวหอมมะลิ', '1,250'], ['3', 'น้ำปลา', '860'], ['4', 'มะม่วง', '2,140'], ['5', 'กาแฟ', '1,575'], ['6', 'รวม', '']]
        : [['', 'Product', 'Sales'], ['2', 'Jasmine rice', '1,250'], ['3', 'Fish sauce', '860'], ['4', 'Mango', '2,140'], ['5', 'Coffee', '1,575'], ['6', 'Total', '']];
      const cells = [];
      rows.forEach((r, i) => r.forEach((v, j) => cells.push(el(g, (i === 0 || j === 0 ? 'h' : '') + (j === 2 ? ' n' : ''), null, v))));
      const total = cells[17], vals = [1250, 860, 2140, 1575];
      return (t) => {
        const typed = Math.round(part(t, 0.05, 0.3) * 11);
        fx.lastChild.textContent = '=SUM(C2:C5)'.slice(0, typed);
        vals.forEach((_, i) => cells[5 + i * 3].classList.toggle('on', t > 0.32 + i * 0.06 && t < 0.92));
        let acc = 0;
        vals.forEach((v, i) => (acc += v * part(t, 0.32 + i * 0.06, 0.4 + i * 0.06)));
        total.textContent = t > 0.32 ? Math.round(acc).toLocaleString('en-US') : '';
        total.classList.toggle('sum', t > 0.6);
      };
    },
    sort(root) {
      const g = el(root, 'sc');
      const data = lang === 'th' ? [['มะม่วง', 2140], ['กาแฟ', 1575], ['ข้าวหอมมะลิ', 1250], ['น้ำปลา', 860], ['ส้มโอ', 640]] : [['Mango', 2140], ['Coffee', 1575], ['Jasmine rice', 1250], ['Fish sauce', 860], ['Pomelo', 640]];
      const start = [2, 3, 0, 4, 1];
      const head = el(g, 'grid', { left: '12px', right: '12px', top: '12px', gridTemplateColumns: '1fr 110px' });
      el(head, 'h', null, lang === 'th' ? 'สินค้า' : 'Product');
      const hv = el(head, 'h n', null, lang === 'th' ? 'ยอดขาย' : 'Sales');
      const rows = data.map((d) => { const r = el(g, 'grid', { left: '12px', right: '12px', gridTemplateColumns: '1fr 110px', borderRadius: '0', transition: 'none' }); el(r, '', null, d[0]); el(r, 'n', null, d[1].toLocaleString('en-US')); return r; });
      const badge = el(root, 'badge', { right: '18px', bottom: '18px' }, lang === 'th' ? 'เรียงจากมากไปน้อย ✓' : 'Sorted high to low ✓');
      return (t) => {
        const p = part(t, 0.3, 0.62);
        rows.forEach((r, i) => { r.style.top = px(12 + 27 * (1 + lerp(start.indexOf(i), i, p))); r.style.zIndex = i; });
        hv.textContent = (lang === 'th' ? 'ยอดขาย' : 'Sales') + (t > 0.2 ? ' ↓' : '');
        hv.parentNode.children[1].classList.toggle('on', t > 0.2 && t < 0.95);
        show(badge, part(t, 0.7, 0.8));
      };
    },
    xlsx(root) {
      return fileScene(root, 'xlsx', lang === 'th' ? 'ยอดขายปี 2569.xlsx' : 'Sales 2026.xlsx', (b) => {
        const g = el(b, 'grid', { left: '12px', right: '12px', top: '12px', gridTemplateColumns: '28px repeat(4, 1fr)' });
        for (let i = 0; i < 40; i++) el(g, (i < 5 || i % 5 === 0 ? 'h' : 'n'), null, i < 5 ? ' ABCD'[i] : i % 5 === 0 ? String(i / 5) : String(Math.round(rnd() * 900 + 100)));
      }, lang === 'th' ? 'บันทึกเป็น .xlsx แล้ว ✓' : 'Saved as .xlsx ✓');
    },
    db(root) {
      const fx = el(root, 'fx', null, '<b>SQL</b><span></span>');
      const g = el(root, 'grid', { left: '12px', right: '12px', top: '46px', gridTemplateColumns: '1fr 90px 90px' });
      const rows = lang === 'th' ? [['ชื่อ', 'จังหวัด', 'ยอด'], ['ร้านสมใจ', 'เชียงใหม่', '4,200'], ['ร้านใจดี', 'ลำปาง', '3,150'], ['ร้านมีสุข', 'เชียงใหม่', '2,980'], ['ร้านรุ่งเรือง', 'น่าน', '1,700'], ['ร้านพอใจ', 'เชียงใหม่', '1,240']]
        : [['Name', 'Province', 'Total'], ['Somjai', 'Chiang Mai', '4,200'], ['Jaidee', 'Lampang', '3,150'], ['Meesuk', 'Chiang Mai', '2,980'], ['Rungruang', 'Nan', '1,700'], ['Porjai', 'Chiang Mai', '1,240']];
      const cells = [];
      rows.forEach((r, i) => r.forEach((v, j) => cells.push(el(g, (i === 0 ? 'h' : '') + (j === 2 ? ' n' : ''), null, v))));
      const sql = lang === 'th' ? "SELECT * WHERE จังหวัด = 'เชียงใหม่'" : "SELECT * WHERE Province = 'Chiang Mai'";
      return (t) => {
        fx.lastChild.textContent = sql.slice(0, Math.round(part(t, 0.05, 0.4) * sql.length));
        const hit = t > 0.48 && t < 0.95;
        [1, 2, 3, 4, 5].forEach((r) => {
          const keep = r === 1 || r === 3 || r === 5;
          for (let j = 0; j < 3; j++) {
            const c = cells[r * 3 + j];
            c.classList.toggle('on', hit && keep);
            c.style.opacity = hit && !keep ? 0.3 : 1;
          }
        });
      };
    },
    slides(root) {
      const titles = lang === 'th' ? ['แผนงานปีหน้า', 'ผลงานไตรมาสนี้', 'ขอบคุณครับ'] : ['Plans for next year', 'This quarter', 'Thank you'];
      const thumbs = titles.map((_, i) => { const th = el(root, 'thumb', { left: '12px', top: px(12 + i * 62), width: '84px', height: '52px' }); el(th, 'slide', { inset: '0', borderRadius: '0' }); return th; });
      const main = el(root, 'slide', { left: '108px', right: '12px', top: '12px', bottom: '40px' }, '<h3></h3><p></p>');
      const bar = el(root, null, { position: 'absolute', left: '108px', right: '12px', bottom: '12px', height: '20px', display: 'flex', gap: '6px' }, '<span class="pill c" style="width:40px;height:20px;border-radius:6px"></span><span class="pill" style="width:60px;height:20px;border-radius:6px"></span><span class="pill" style="width:30px;height:20px;border-radius:6px"></span>');
      void bar;
      return (t) => {
        const i = Math.min(2, Math.floor(t * 3));
        thumbs.forEach((th, k) => th.classList.toggle('on', k === i));
        const local = (t * 3) % 1, title = titles[i];
        main.firstChild.textContent = title.slice(0, Math.round(part(local, 0.05, 0.6) * title.length));
        main.lastChild.textContent = local > 0.6 ? (lang === 'th' ? 'IngUn Kui • สไลด์ที่ ' : 'IngUn Kui • slide ') + (i + 1) : '';
      };
    },
    pdf(root) {
      const pg = page(root, 9, { label: 'PDF' });
      const sel = el(pg, null, { position: 'absolute', left: '14px', top: '58px', height: '26px', border: '1.5px solid var(--c)', borderRadius: '4px', background: 'var(--card)', padding: '2px 6px', fontSize: '12.5px', lineHeight: '20px', whiteSpace: 'nowrap', overflow: 'hidden' });
      const before = lang === 'th' ? 'กำหนดส่งงานวันที่ 15' : 'Due on the 15th', after = lang === 'th' ? 'กำหนดส่งงานวันที่ 20 มกราคม' : 'Due on January 20';
      const badge = el(root, 'badge', { right: '24px', bottom: '24px' }, lang === 'th' ? 'บันทึกเป็น PDF ใหม่ ✓' : 'Saved as a new PDF ✓');
      return (t) => {
        show(sel, part(t, 0.1, 0.2), 0);
        sel.style.width = px(lerp(150, 230, part(t, 0.35, 0.65)));
        const typing = part(t, 0.35, 0.65);
        sel.innerHTML = (t < 0.35 ? before : after.slice(0, Math.max(0, Math.round(lerp(before.length - 2, after.length, typing))))) + (t > 0.3 && t < 0.7 ? '<span class="caret"></span>' : '');
        show(badge, part(t, 0.75, 0.85));
      };
    },
    present(root) {
      const s = el(root, 'slide', null, '<h3>' + (lang === 'th' ? 'สรุปผลการดำเนินงาน' : 'Results at a glance') + '</h3><p>IngUn Kui</p>');
      const bars = el(s, 'bars', { right: '8%', bottom: '14%' }, '<i></i><i></i><i></i>');
      const badge = el(root, 'badge', { left: '50%', top: '14px', transform: 'translateX(-50%)' }, lang === 'th' ? 'นำเสนอเต็มจอ • F5' : 'Full screen • F5');
      return (t) => {
        const p = part(t, 0.2, 0.5) * (1 - part(t, 0.92, 1));
        Object.assign(s.style, { left: px(lerp(56, 0, p)), right: px(lerp(56, 0, p)), top: px(lerp(48, 0, p)), bottom: px(lerp(48, 0, p)), borderRadius: px(lerp(6, 0, p)) });
        s.firstChild.style.fontSize = px(lerp(16, 22, p));
        [...bars.children].forEach((b, i) => (b.style.height = px(lerp(6, [36, 56, 44][i], part(t, 0.5 + i * 0.05, 0.7 + i * 0.05)))));
        show(badge, part(t, 0.45, 0.55) * (1 - part(t, 0.85, 0.92)));
      };
    },
    pptx(root) {
      return fileScene(root, 'pptx', lang === 'th' ? 'นำเสนอลูกค้า.pptx' : 'Client pitch.pptx', (b) => {
        for (let i = 0; i < 6; i++) { const th = el(b, 'thumb', { left: px(12 + (i % 3) * 136), top: px(12 + Math.floor(i / 3) * 96), width: '124px', height: '82px' }); el(th, 'slide', { inset: '0', borderRadius: '0' }, `<p style="top:40%;font-size:11px">${i + 1}</p>`); }
      }, lang === 'th' ? 'ส่งออกเป็น PDF แล้ว ✓' : 'Exported as PDF ✓');
    },
    apps(root) {
      const list = [['kean', 'IngUn Kean'], ['kid', 'IngUn Kid'], ['kui', 'IngUn Kui']];
      const tiles = list.map(([id, n], i) => el(root, 'tile', { left: px(23 + i * 126), top: '52px', width: '114px', height: '150px' }, `<img src="../assets/ingun-${id}.png" alt=""><span>${n}</span><u>${lang === 'th' ? 'เปิด' : 'Open'}</u>`));
      const badge = el(root, 'badge', { right: '18px', bottom: '18px' }, lang === 'th' ? 'ติดตั้งแล้ว 3 โปรแกรม' : '3 apps installed');
      return (t) => {
        tiles.forEach((e, i) => { const p = part(t, 0.08 + i * 0.1, 0.3 + i * 0.1); e.style.opacity = p; e.style.transform = `scale(${lerp(0.85, 1, p)})`; });
        show(badge, part(t, 0.6, 0.7));
      };
    },
    update(root) {
      const r = 46, c = 2 * Math.PI * r;
      const box = el(root, null, { position: 'absolute', left: '50%', top: '40px', transform: 'translateX(-50%)', width: '120px', height: '120px' },
        `<svg class="ring" viewBox="0 0 120 120" width="120" height="120"><circle cx="60" cy="60" r="${r}" stroke="var(--line)"/><circle cx="60" cy="60" r="${r}" stroke="var(--c)" stroke-linecap="round" transform="rotate(-90 60 60)" stroke-dasharray="${c}" stroke-dashoffset="${c}"/></svg><b style="position:absolute;inset:0;display:grid;place-items:center;font-size:22px"></b>`);
      const arc = box.querySelectorAll('circle')[1], label = box.querySelector('b');
      const text = el(root, null, { position: 'absolute', left: '0', right: '0', top: '178px', textAlign: 'center', fontSize: '13px', fontWeight: '600' });
      return (t) => {
        const p = part(t, 0.1, 0.62);
        arc.setAttribute('stroke-dashoffset', c * (1 - p));
        label.textContent = p >= 1 ? '✓' : Math.round(p * 100) + '%';
        text.textContent = p >= 1 ? (lang === 'th' ? 'เป็นเวอร์ชันล่าสุดแล้ว' : 'Up to date') : (lang === 'th' ? 'กำลังตรวจสอบอัปเดต…' : 'Checking for updates…');
      };
    },
    fonts(root) {
      const fonts = ['TH Sarabun New', 'Loma', 'Kinnari', 'Garuda'];
      const rows = fonts.map((f, i) => el(root, 'font', { top: px(16 + i * 48) }, `<b style="font-family:'${f}'">กขค</b><span>${f}</span><i>${lang === 'th' ? 'ใช้ได้ทุกโปรแกรม' : 'In every app'}</i>`));
      return (t) => rows.forEach((e, i) => { const p = part(t, 0.08 + i * 0.12, 0.28 + i * 0.12); e.style.opacity = p; e.style.transform = `translateX(${(1 - p) * 40}px)`; });
    },
    help(root) {
      const names = [['kean', 'Kean'], ['kid', 'Kid'], ['kui', 'Kui']];
      const cards = names.map(([id, n], i) => el(root, 'tile', { left: px(23 + i * 126), top: '24px', width: '114px', height: '130px' }, `<img src="../assets/ingun-${id}.png" alt=""><span>${lang === 'th' ? 'คู่มือ ' : 'Manual: '}${n}</span><u>Word • PDF</u>`));
      const send = el(root, 'badge', { left: '50%', bottom: '28px', transform: 'translateX(-50%)', padding: '9px 18px', fontSize: '12.5px' }, lang === 'th' ? 'ส่งความเห็นถึงทีมงาน' : 'Write to the team');
      return (t) => { cards.forEach((e, i) => show(e, part(t, 0.08 + i * 0.1, 0.3 + i * 0.1), 14)); send.style.opacity = part(t, 0.55, 0.65); };
    },
  };

  // ---- the screens
  let step = 'welcome', scene = 0, frame = null, started = 0, progress = 0;
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const SCENE_MS = 5200;

  function setStep(s) {
    step = s;
    document.querySelectorAll('.step').forEach((e) => e.classList.toggle('on', e.dataset.step === s));
    $('options').hidden = s !== 'options';
    $('features').hidden = s === 'options';
    document.body.classList.toggle('done', s === 'done');
    $('x').disabled = s === 'working';
    $('lead').textContent = s === 'done' ? fill(say(info.updating ? 'updatedInfo' : 'readyInfo')) : app()[1];
    const focus = { welcome: 'go', options: 'go2', done: 'launch', failed: 'retry' }[s];
    if (focus) setTimeout(() => $(focus).focus(), 60);
    if (s === 'done') { $('features').querySelectorAll('li').forEach((li) => li.classList.remove('on')); }
  }

  const app = () => APPS[info.app][lang];

  function showScene(i) {
    scene = i;
    $('features').querySelectorAll('li').forEach((li, k) => li.classList.toggle('on', k === i));
    const root = $('scene');
    root.innerHTML = '';
    seed = 7 + i;
    $('sceneTitle').textContent = app()[2][i][0];
    frame = SCENES[APPS[info.app].scenes[i]](root);
    started = performance.now();
    frame(still ? 0.7 : 0);
  }

  function tick(now) {
    if (step !== 'done' && frame && !still && !document.hidden) {
      const t = (now - started) / SCENE_MS;
      if (t >= 1) showScene((scene + 1) % 4);
      else frame(t);
    }
    requestAnimationFrame(tick);
  }

  function setProgress(v) {
    if (v < progress) return;
    progress = v;
    $('bar').style.width = (v * 100).toFixed(1) + '%';
    $('pct').textContent = Math.round(v * 100) + '%';
  }

  async function install() {
    progress = 0;
    setProgress(0);
    setStep('working');
    try {
      const dir = info.hasOptions ? $('folder').value.trim() : null;
      await invoke('setup_install', { dir: dir || null, shortcut: $('shortcut').checked });
      setProgress(1);
      setTimeout(() => setStep('done'), 250);
    } catch (e) {
      $('error').textContent = String(e && e.message ? e.message : e);
      $('error').title = $('error').textContent;
      setStep('failed');
    }
  }

  async function start() {
    info = await invoke('setup_info');
    document.body.classList.add(info.app);
    if (info.platform === 'mac') document.body.classList.add('mac');
    document.documentElement.lang = lang;
    document.title = info.name;
    const a = app();
    $('name').textContent = info.name;
    $('kind').textContent = a[0];
    $('ver').textContent = info.version;
    document.querySelectorAll('[data-t]').forEach((e) => (e.textContent = say(e.dataset.t)));
    document.querySelectorAll('[data-tip]').forEach((e) => (e.title = say(e.dataset.tip)));
    const word = say(info.updating ? 'update' : 'install');
    $('go').textContent = word;
    $('go2').textContent = word;
    $('launch').textContent = fill(say('launch'));
    $('more').hidden = !info.hasOptions;
    $('folder').value = info.dir;
    $('installing').textContent = say(info.updating ? 'updating' : 'installing');
    const ul = $('features');
    a[2].forEach(([title, text], i) => {
      const li = document.createElement('li');
      li.innerHTML = `<svg viewBox="0 0 24 24">${ICON[APPS[info.app].icons[i]]}</svg><div><b></b><span></span></div>`;
      li.querySelector('b').textContent = title;
      li.querySelector('span').textContent = text;
      li.addEventListener('click', () => step !== 'done' && showScene(i));
      ul.appendChild(li);
    });
    showScene(0);
    requestAnimationFrame(tick);
    setStep(q.get('step') || 'welcome');
    if (q.get('step') === 'working') setProgress(0.46);
    if (info.auto) setTimeout(install, 1500);
  }

  // Bind by id, since the step labels are set after load.
  document.querySelector('[data-step="working"] b').id = 'installing';
  $('go').onclick = install;
  $('go2').onclick = install;
  $('more').onclick = () => setStep('options');
  $('back').onclick = () => setStep('welcome');
  $('retry').onclick = install;
  $('launch').onclick = async () => {
    try { await invoke('setup_launch'); } catch (e) { $('error').textContent = String(e); setStep('failed'); }
  };
  $('close').onclick = () => invoke('setup_window', { action: 'close' });
  $('x').onclick = () => invoke('setup_window', { action: 'close' });
  $('min').onclick = () => invoke('setup_window', { action: 'minimize' });
  $('drag').addEventListener('mousedown', (e) => { if (e.button === 0) invoke('setup_window', { action: 'drag' }); });
  $('change').onclick = async () => {
    const picked = await invoke('setup_pick_folder', { current: $('folder').value });
    if (picked) $('folder').value = picked.replace(/[\\/]+$/, '') + '\\' + info.name;
  };
  $('options').addEventListener('submit', (e) => { e.preventDefault(); install(); });
  listen('setup-progress', (e) => setProgress(Number(e.payload) || 0));
  start();
})();
