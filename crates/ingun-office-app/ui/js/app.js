const invoke = window.__TAURI__?.core?.invoke;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

let toastTimer;
function showToast(msg) {
  const el = $('#toast');
  el.textContent = msg;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.hidden = true), 3000);
}

// Tabs
$$('.tab').forEach((btn) =>
  btn.addEventListener('click', () => {
    const t = btn.dataset.tab;
    $$('.tab').forEach((b) => b.classList.toggle('active', b === btn));
    $$('.pane').forEach((p) => p.classList.toggle('active', p.id === `pane-${t}`));
  })
);

async function detectApps() {
  if (!invoke) return;
  try {
    const info = await invoke('get_suite_info');
    $('#verPill').textContent = `v${info.version} • ทดลองใช้ฟรี`;
    $('#osInfo').textContent = `${info.os} (${info.arch})`;

    const detected = await invoke('office_detect_installed_apps');
    const mapping = [
      ['kean', '#statusKean'],
      ['kid', '#statusKid'],
      ['kui', '#statusKui'],
    ];
    for (const [id, sel] of mapping) {
      const st = detected[id];
      const badge = $(sel);
      if (st?.installed) {
        badge.textContent = `✅ ติดตั้งแล้ว (v${st.version})`;
        badge.className = 'status-badge ok';
        badge.title = st.path;
      } else {
        badge.textContent = 'ยังไม่ได้ติดตั้ง';
        badge.className = 'status-badge miss';
      }
    }

    const saved = await invoke('office_get_install_state');
    $('#chkKean').checked = saved.install_kean !== false;
    $('#chkKid').checked = saved.install_kid !== false;
    $('#chkKui').checked = saved.install_kui !== false;
  } catch (e) {
    showToast(`โหลดข้อมูลไม่สำเร็จ: ${e}`);
  }
}

$$('[data-launch]').forEach((btn) =>
  btn.addEventListener('click', async () => {
    const appId = btn.dataset.launch;
    if (!invoke) return showToast(`กรุณาเปิดผ่าน IngUn Office.app เพื่อเปิดแอป ${appId}`);
    try {
      const msg = await invoke('office_launch_app', { appId });
      showToast(msg);
    } catch (e) {
      showToast(`${e}`);
    }
  })
);

$('#btnSelectAll').addEventListener('click', () => {
  $('#chkKean').checked = true;
  $('#chkKid').checked = true;
  $('#chkKui').checked = true;
  showToast('เลือกติดตั้ง/อัปเดตทั้ง 3 โปรแกรมแล้ว');
});

$('#btnApplyInstall').addEventListener('click', async () => {
  if (!invoke) return showToast('บันทึกได้ในแอป IngUn Office');
  try {
    await invoke('office_apply_install_selection', {
      selection: {
        install_kean: $('#chkKean').checked,
        install_kid: $('#chkKid').checked,
        install_kui: $('#chkKui').checked,
        install_dir: '/Applications',
      },
    });
    showToast('บันทึกการเลือกติดตั้ง/อัปเดตเรียบร้อย');
  } catch (e) {
    showToast(`บันทึกไม่สำเร็จ: ${e}`);
  }
});

function escapeText(v) {
  return String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

async function checkUpdates() {
  $$('.tab').forEach((b) => b.classList.toggle('active', b.dataset.tab === 'updates'));
  $$('.pane').forEach((p) => p.classList.toggle('active', p.id === 'pane-updates'));
  const serverUrl = $('#serverUrl').value.trim();
  if (!invoke) return showToast('กรุณาเปิดผ่านแอป IngUn Office เพื่อเชื่อมต่ออัปเดต');
  try {
    const res = await invoke('office_check_updates', { serverUrl });
    $('#updateBox').innerHTML = `
      <h3>${res.has_update ? `🎉 มีเวอร์ชันใหม่: v${escapeText(res.latest_version)}` : `✅ เป็นเวอร์ชันล่าสุดแล้ว (v${escapeText(res.current_version || '')})`}</h3>
      <p>${res.has_update ? 'ดาวน์โหลดรุ่นใหม่ได้ที่ ingun-office.vercel.app' : escapeText(res.notes || '')}</p>`;
    showToast('ตรวจสอบอัปเดตเสร็จสิ้น');
  } catch (e) {
    showToast(`ไม่สามารถเชื่อมต่อเซิร์ฟเวอร์อัปเดตได้ (${e})`);
  }
}
$('#btnCheckUpdate').addEventListener('click', checkUpdates);
$('#btnCheckNow').addEventListener('click', checkUpdates);

$('#reportForm').addEventListener('submit', async (ev) => {
  ev.preventDefault();
  const serverUrl = $('#serverUrl').value.trim();
  const payload = {
    app: $('#repApp').value,
    version: '0.1.4',
    category: $('#repCat').value,
    author_name: $('#repName').value.trim(),
    contact_email: $('#repEmail').value.trim() || null,
    title: $('#repTitle').value.trim(),
    message: $('#repMsg').value.trim(),
    os_info: navigator.platform || 'macOS',
  };
  if (!invoke) return showToast('กรุณาเปิดผ่านแอป IngUn Office เพื่อส่งรายงาน');
  $('#repStatus').textContent = 'กำลังส่ง...';
  try {
    await invoke('office_submit_feedback', {
      serverUrl,
      payload,
      publishToBoard: $('#repPublic').checked,
    });
    $('#repStatus').textContent = '✅ ส่งรายงานสำเร็จแล้ว';
    $('#reportForm').reset();
    showToast('ขอบคุณสำหรับข้อมูลแจ้งปัญหา/ข้อเสนอแนะ');
  } catch (e) {
    $('#repStatus').textContent = 'ส่งไม่สำเร็จ (ตรวจสอบการเชื่อมต่อเซิร์ฟเวอร์)';
    showToast(`ส่งไม่สำเร็จ: ${e}`);
  }
});

detectApps();
