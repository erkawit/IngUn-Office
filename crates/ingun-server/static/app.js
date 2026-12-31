function esc(str) {
  return String(str ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

function fmtDate(iso) {
  try {
    return new Date(iso).toLocaleString('th-TH', { dateStyle: 'medium', timeStyle: 'short' });
  } catch {
    return iso || '';
  }
}

function catLabel(cat) {
  return { qa: 'ถาม-ตอบ', bug: 'แจ้งปัญหา', suggestion: 'เสนอปรับปรุง', update: 'ประกาศอัปเดต' }[cat] || cat;
}

function statusLabel(st) {
  return { open: 'รอตรวจสอบ', investigating: 'กำลังดำเนินการ', resolved: 'แก้ไขแล้ว', closed: 'ปิดงาน' }[st] || st;
}

function closeModals() {
  document.querySelectorAll('.modal-backdrop').forEach((m) => m.classList.remove('open'));
}

// ---------- Landing Page ----------
async function initHomePage() {
  if (!document.getElementById('releasesList')) return;
  try {
    const prodRes = await fetch('/api/products');
    const prod = await prodRes.json();
    const p = prod.pricing;
    document.getElementById('singlePrice').textContent = p.single_app_thb.toLocaleString('th-TH');
    document.getElementById('bundlePrice').textContent = p.bundle_all_three_thb.toLocaleString('th-TH');
    document.getElementById('savingsPrice').textContent = p.savings_thb.toLocaleString('th-TH');
    document.getElementById('pricingNotice').textContent = p.trial_notice_th;
    document.getElementById('latestVersion').textContent = 'v' + prod.latest_version;
    const banner = document.getElementById('trialBanner');
    if (p.trial_active) {
      banner.textContent = 'ทดลองใช้งานฟรี! ' + p.trial_notice_th;
    } else {
      banner.textContent = `เปิดจำหน่ายแล้ว ซื้อขาดโปรแกรมละ ${p.single_app_thb} บาท หรือชุด 3 โปรแกรม ${p.bundle_all_three_thb} บาท`;
    }

    const updRes = await fetch('/api/updates');
    const upd = await updRes.json();
    const list = document.getElementById('releasesList');
    list.innerHTML = upd.releases
      .map(
        (r) => `
      <div class="timeline-item">
        <div class="post-meta">
          <span class="badge official">v${esc(r.version)}</span>
          <strong>${esc(r.app)}</strong>
          <span>${esc(fmtDate(r.released_at))}</span>
        </div>
        <h3 style="margin:6px 0 4px;">${esc(r.title)}</h3>
        <p style="margin:0 0 8px;color:#475569;">${esc(r.summary)}</p>
        <ul class="check-list" style="margin:0;">
          ${(r.notes || []).map((n) => `<li>${esc(n)}</li>`).join('')}
        </ul>
      </div>`
      )
      .join('');
  } catch (e) {
    console.error(e);
  }
}

// ---------- Webboard Page ----------
let boardCategory = 'all';
let activePostId = null;

function openNewPostModal() {
  document.getElementById('newPostModal').classList.add('open');
}

async function loadBoardPosts() {
  const container = document.getElementById('boardPosts');
  if (!container) return;
  const q = document.getElementById('boardSearch')?.value || '';
  const url = `/api/webboard?category=${encodeURIComponent(boardCategory)}&q=${encodeURIComponent(q)}`;
  const res = await fetch(url);
  const data = await res.json();
  if (!data.posts.length) {
    container.innerHTML = '<div class="card" style="text-align:center;color:#64748b;">ยังไม่มีกระทู้ในหมวดนี้</div>';
    return;
  }
  container.innerHTML = data.posts
    .map(
      (p) => `
    <div class="post-card" onclick="openThread('${esc(p.id)}')">
      <div class="post-meta">
        ${p.pinned ? '<span class="badge orange">ปักหมุด</span>' : ''}
        <span class="badge blue">${esc(catLabel(p.category))}</span>
        <span class="badge status-${esc(p.status)}">${esc(statusLabel(p.status))}</span>
        ${p.is_official ? '<span class="badge official">ทีมงาน IngUn</span>' : ''}
        <span>แอป: <strong>${esc(p.app)}</strong></span>
        <span>โดย ${esc(p.author_name)}</span>
        <span>• ${esc(fmtDate(p.created_at))}</span>
        <span>• ${p.reply_count} คำตอบ</span>
      </div>
      <h3 style="margin:4px 0;">${esc(p.title)}</h3>
      <p style="margin:0;color:#475569;font-size:0.95rem;">${esc(p.body.slice(0, 180))}${p.body.length > 180 ? '...' : ''}</p>
    </div>`
    )
    .join('');
}

async function openThread(id) {
  activePostId = id;
  const res = await fetch(`/api/webboard/${encodeURIComponent(id)}`);
  const data = await res.json();
  const p = data.post;
  const repliesHtml = (data.replies || [])
    .map(
      (r) => `
    <div class="reply-box ${r.is_official ? 'official' : ''}">
      <div class="post-meta">
        ${r.is_official ? '<span class="badge official">✓ ยืนยันโดยทีมงาน</span>' : ''}
        <strong>${esc(r.author_name)}</strong>
        <span>${esc(fmtDate(r.created_at))}</span>
      </div>
      <div style="white-space:pre-line;">${esc(r.body)}</div>
    </div>`
    )
    .join('');

  document.getElementById('threadContent').innerHTML = `
    <div class="post-meta">
      <span class="badge blue">${esc(catLabel(p.category))}</span>
      <span class="badge status-${esc(p.status)}">${esc(statusLabel(p.status))}</span>
      <span>โดย ${esc(p.author_name)} • ${esc(fmtDate(p.created_at))}</span>
    </div>
    <h2 style="margin:6px 0 10px;">${esc(p.title)}</h2>
    <div style="white-space:pre-line;padding:12px 0;">${esc(p.body)}</div>
    <h4 style="margin:14px 0 6px;">การตอบกลับ (${(data.replies || []).length})</h4>
    ${repliesHtml || '<p style="color:#64748b;">ยังไม่มีคำตอบ</p>'}
  `;
  document.getElementById('threadModal').classList.add('open');
}

function initBoardPage() {
  if (!document.getElementById('boardPosts')) return;
  document.querySelectorAll('#boardTabs .tab-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('#boardTabs .tab-btn').forEach((b) => b.classList.remove('active'));
      btn.classList.add('active');
      boardCategory = btn.dataset.cat;
      loadBoardPosts();
    });
  });
  document.getElementById('boardSearch').addEventListener('input', loadBoardPosts);
  document.getElementById('newPostForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    const payload = Object.fromEntries(fd.entries());
    const res = await fetch('/api/webboard', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    if (res.ok) {
      e.target.reset();
      closeModals();
      loadBoardPosts();
    }
  });
  document.getElementById('replyForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    if (!activePostId) return;
    const fd = new FormData(e.target);
    const res = await fetch(`/api/webboard/${encodeURIComponent(activePostId)}/replies`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(Object.fromEntries(fd.entries())),
    });
    if (res.ok) {
      e.target.reset();
      openThread(activePostId);
      loadBoardPosts();
    }
  });
  loadBoardPosts();
}

// ---------- Admin Page ----------
function getAdminToken() {
  return localStorage.getItem('ingun_admin_token') || '';
}

async function adminFetch(url, opts = {}) {
  return fetch(url, {
    ...opts,
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${getAdminToken()}`,
      ...(opts.headers || {}),
    },
  });
}

async function adminLogout() {
  await adminFetch('/api/admin/logout', { method: 'POST' }).catch(() => {});
  localStorage.removeItem('ingun_admin_token');
  location.reload();
}

async function loadAdminDashboard() {
  const res = await adminFetch('/api/admin/overview');
  if (!res.ok) {
    document.getElementById('adminLoginCard').classList.remove('hidden');
    document.getElementById('adminDashboard').classList.add('hidden');
    document.getElementById('logoutBtn').classList.add('hidden');
    return;
  }
  const data = await res.json();
  document.getElementById('adminLoginCard').classList.add('hidden');
  document.getElementById('adminDashboard').classList.remove('hidden');
  document.getElementById('logoutBtn').classList.remove('hidden');

  const s = data.stats;
  document.getElementById('adminKpis').innerHTML = `
    <div class="kpi-card"><div>ปัญหา/ข้อเสนอทั้งหมด</div><div class="num">${s.total_tickets}</div></div>
    <div class="kpi-card"><div>รอตรวจสอบ</div><div class="num" style="color:var(--danger);">${s.open_tickets}</div></div>
    <div class="kpi-card"><div>กำลังดำเนินการ</div><div class="num" style="color:var(--kui);">${s.investigating_tickets}</div></div>
    <div class="kpi-card"><div>กระทู้เว็บบอร์ด</div><div class="num" style="color:var(--kid);">${s.total_posts}</div></div>
  `;

  const sf = document.getElementById('settingsForm');
  sf.trial_active.checked = data.settings.trial_active;
  sf.single_app_thb.value = data.settings.single_app_thb;
  sf.bundle_all_three_thb.value = data.settings.bundle_all_three_thb;
  sf.trial_notice_th.value = data.settings.trial_notice_th;

  document.getElementById('adminTickets').innerHTML = data.tickets
    .map(
      (t) => `
    <div class="reply-box" style="margin-bottom:12px;">
      <div class="post-meta">
        <span class="badge status-${esc(t.status)}">${esc(statusLabel(t.status))}</span>
        <strong>${esc(t.app)} v${esc(t.version)}</strong>
        <span>${esc(t.os_info)}</span>
        <span>โดย ${esc(t.author_name)}</span>
      </div>
      <strong>${esc(t.title)}</strong>
      <p style="margin:4px 0 8px;">${esc(t.message)}</p>
      <div style="display:grid;grid-template-columns:180px 1fr auto;gap:8px;align-items:center;">
        <select id="tstatus-${esc(t.id)}">
          <option value="open" ${t.status === 'open' ? 'selected' : ''}>รอตรวจสอบ</option>
          <option value="investigating" ${t.status === 'investigating' ? 'selected' : ''}>กำลังดำเนินการ</option>
          <option value="resolved" ${t.status === 'resolved' ? 'selected' : ''}>แก้ไขแล้ว</option>
          <option value="closed" ${t.status === 'closed' ? 'selected' : ''}>ปิดงาน</option>
        </select>
        <input id="treply-${esc(t.id)}" value="${esc(t.staff_reply || '')}" placeholder="ข้อความตอบกลับจากทีมงาน..." />
        <button class="btn btn-primary btn-sm" onclick="saveTicket('${esc(t.id)}')">บันทึก</button>
      </div>
    </div>`
    )
    .join('');

  document.getElementById('adminPosts').innerHTML = data.posts
    .map(
      (p) => `
    <div class="reply-box" style="margin-bottom:12px;">
      <div class="post-meta">
        <span class="badge blue">${esc(catLabel(p.category))}</span>
        <span class="badge status-${esc(p.status)}">${esc(statusLabel(p.status))}</span>
        <strong>${esc(p.title)}</strong>
        <span>(${p.reply_count} คำตอบ)</span>
      </div>
      <div style="display:grid;grid-template-columns:1fr 160px auto;gap:8px;align-items:center;">
        <input id="preply-${esc(p.id)}" placeholder="ตอบกลับอย่างเป็นทางการ (Official Badge)..." />
        <select id="pstatus-${esc(p.id)}">
          <option value="open">รอตรวจสอบ</option>
          <option value="investigating">กำลังดำเนินการ</option>
          <option value="resolved" selected>แก้ไขแล้ว</option>
        </select>
        <button class="btn btn-primary btn-sm" onclick="sendOfficialReply('${esc(p.id)}')">ตอบกลับ</button>
      </div>
    </div>`
    )
    .join('');
}

async function saveTicket(id) {
  const status = document.getElementById('tstatus-' + id).value;
  const staff_reply = document.getElementById('treply-' + id).value;
  await adminFetch(`/api/admin/feedback/${encodeURIComponent(id)}`, {
    method: 'POST',
    body: JSON.stringify({ status, staff_reply }),
  });
  loadAdminDashboard();
}

async function sendOfficialReply(id) {
  const body = document.getElementById('preply-' + id).value;
  if (!body.trim()) return;
  const status = document.getElementById('pstatus-' + id).value;
  await adminFetch(`/api/admin/webboard/${encodeURIComponent(id)}/official-reply`, {
    method: 'POST',
    body: JSON.stringify({ body, status }),
  });
  loadAdminDashboard();
}

function initAdminPage() {
  if (!document.getElementById('adminLoginForm')) return;
  document.getElementById('adminLoginForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const fd = new FormData(e.target);
    const res = await fetch('/api/admin/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(Object.fromEntries(fd.entries())),
    });
    const data = await res.json();
    if (!res.ok) {
      document.getElementById('loginError').textContent = data.error || 'เข้าสู่ระบบไม่สำเร็จ';
      return;
    }
    localStorage.setItem('ingun_admin_token', data.token);
    loadAdminDashboard();
  });

  document.getElementById('settingsForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    await adminFetch('/api/admin/settings', {
      method: 'POST',
      body: JSON.stringify({
        trial_active: f.trial_active.checked,
        trial_notice_th: f.trial_notice_th.value,
        single_app_thb: Number(f.single_app_thb.value),
        bundle_all_three_thb: Number(f.bundle_all_three_thb.value),
      }),
    });
    alert('บันทึกการตั้งค่าแล้ว');
    loadAdminDashboard();
  });

  document.getElementById('releaseForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const f = e.target;
    const notes = f.notes.value.split('\n').map((s) => s.trim()).filter(Boolean);
    const res = await adminFetch('/api/admin/releases', {
      method: 'POST',
      body: JSON.stringify({
        version: f.version.value,
        app: f.app.value,
        title: f.title.value,
        summary: f.summary.value,
        notes,
        download_url: f.download_url.value,
        mandatory: false,
      }),
    });
    if (res.ok) {
      f.reset();
      alert('เผยแพร่อัปเดตและโพสต์ลงเว็บบอร์ดเรียบร้อยแล้ว');
      loadAdminDashboard();
    }
  });

  if (getAdminToken()) loadAdminDashboard();
}

document.addEventListener('DOMContentLoaded', () => {
  initHomePage();
  initBoardPage();
  initAdminPage();
});
