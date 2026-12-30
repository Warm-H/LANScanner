(() => {
  'use strict';

  const S = {
    state: null,
    ui: {
      page: 'scan',
      filter: 'all',
      search: '',
      drawerIp: null,
      drawerAnimFor: null,
      helpOpen: false,
      helpAnim: false,
      logOpen: loadPref('ls-log-open', '1') !== '0',
      theme: loadTheme(),
      lang: 'zh',
      prefsSynced: false,
      openDropdown: null,
      lastNoticeSeq: 0,
      toasts: [],
      toastId: 0,
      editingUser: null,
      editPassword: '',
      credUsername: '',
      credPassword: '',
      noteDraft: null,
      noteDraftIp: null,
      dockerSelected: null,
      pendingLauncher: null,
      demoInit: false,
      updateOpen: false,
      lastUpdateStatus: '',
      lastNotifiedUpdateVersion: '',
    },
  };

  function loadTheme() {
    try {
      return localStorage.getItem('ls-theme') || 'light';
    } catch (e) {
      return 'light';
    }
  }

  function saveTheme(value) {
    try {
      localStorage.setItem('ls-theme', value);
    } catch (e) { /* storage unavailable on opaque origins */ }
  }

  function loadPref(key, fallback) {
    try {
      const val = localStorage.getItem(key);
      return val != null ? val : fallback;
    } catch (e) {
      return fallback;
    }
  }

  function savePref(key, value) {
    try {
      localStorage.setItem(key, String(value));
    } catch (e) { /* ignore */ }
  }

  // ---------------------------------------------------------------------------
  // Icons
  // ---------------------------------------------------------------------------
  const ICONS = {
    scan: '<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><path d="M7 12h10"/>',
    zap: '<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"/>',
    history: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>',
    key: '<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z"/><circle cx="16.5" cy="7.5" r=".5" fill="currentColor"/>',
    help: '<circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><path d="M12 17h.01"/>',
    languages: '<path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/>',
    moon: '<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
    wifi: '<path d="M12 20h.01"/><path d="M2 8.82a15 15 0 0 1 20 0"/><path d="M5 12.859a10 10 0 0 1 14 0"/><path d="M8.5 16.429a5 5 0 0 1 7 0"/>',
    ethernet: '<rect x="2" y="7" width="20" height="10" rx="2"/><path d="M6 11h.01"/><path d="M10 11h.01"/><path d="M14 11h.01"/><path d="M18 11h.01"/>',
    network: '<circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>',
    globe: '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>',
    radar: '<path d="M19.07 4.93A10 10 0 0 0 6.99 3.34"/><path d="M4 6h.01"/><path d="M2.29 9.62A10 10 0 1 0 21.31 8.35"/><path d="M16.24 7.76A6 6 0 1 0 8.23 16.67"/><path d="M12 18h.01"/><path d="M17.99 11.66A6 6 0 0 1 15.77 16.67"/><circle cx="12" cy="12" r="2"/><path d="m13.41 10.59 5.66-5.66"/>',
    search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
    download: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/>',
    copy: '<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
    terminal: '<path d="m4 17 6-6-6-6"/><path d="M12 19h8"/>',
    'chevron-down': '<path d="m6 9 6 6 6-6"/>',
    'chevron-up': '<path d="m18 15-6-6-6 6"/>',
    'chevron-right': '<path d="m9 18 6-6-6-6"/>',
    x: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
    check: '<path d="M20 6 9 17l-5-5"/>',
    'circle-check': '<circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/>',
    'circle-x': '<circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/>',
    'circle-alert': '<circle cx="12" cy="12" r="10"/><path d="M12 8v4"/><path d="M12 16h.01"/>',
    pencil: '<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>',
    trash: '<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/>',
    lock: '<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
    server: '<rect width="20" height="8" x="2" y="2" rx="2" ry="2"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2"/><path d="M6 6h.01"/><path d="M6 18h.01"/>',
    activity: '<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>',
    clock: '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>',
    target: '<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="6"/><circle cx="12" cy="12" r="2"/>',
    code: '<path d="m16 18 6-6-6-6"/><path d="m8 6-6 6 6 6"/>',
    monitor: '<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>',
    'screen-share': '<path d="M13 3H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-3"/><path d="M8 21h8"/><path d="M12 17v4"/><path d="m17 8 5-5"/><path d="M17 3h5v5"/>',
    laptop: '<path d="M20 16V7a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v9m16 0H4m16 0 1.28 2.55a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45L4 16"/>',
    container: '<path d="M22 7.7c0-.6-.4-1.2-.8-1.5l-6.3-3.9a1.72 1.72 0 0 0-1.7 0l-10.3 6c-.5.2-.9.8-.9 1.4v6.6c0 .5.4 1.2.8 1.5l6.3 3.9a1.72 1.72 0 0 0 1.7 0l10.3-6c.5-.3.9-.9.9-1.5z"/><path d="M10 21.9V14L2.1 9.1"/><path d="m10 14 11.9-6.9"/><path d="M14 19.8v-8.1"/><path d="M18 17.5V9.4"/>',
    desktop: '<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>',
    'arrow-left': '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>',
    plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
    info: '<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>',
    github: '<path d="M15 22v-4a4.8 4.8 0 0 0-1-3.5c3 0 6-2 6-5.5.08-1.25-.27-2.48-1-3.5.28-1.15.28-2.35 0-3.5 0 0-1 0-3 1.5-2.64-.5-5.36-.5-8 0C6 2 5 2 5 2c-.3 1.15-.3 2.35 0 3.5A5.403 5.403 0 0 0 4 9c0 3.5 3 5.5 6 5.5-.39.49-.68 1.05-.85 1.65-.17.6-.22 1.23-.15 1.85v4"/><path d="M9 18c-4.51 2-5-2-7-2"/>',
    refresh: '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>',
    power: '<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>',
    'cloud-download': '<path d="M12 13v8l-4-4"/><path d="m12 21 4-4"/><path d="M4.393 15.269A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.436 8.284"/>',
    'arrow-right': '<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>',
    'win-min': '<path d="M5 12h14"/>',
    'win-max': '<rect x="5.5" y="5.5" width="13" height="13" rx="1.5"/>',
  };

  function ic(name, size = 16, stroke = 2) {
    const body = ICONS[name] || '';
    return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;
  }

  // ---------------------------------------------------------------------------
  // Helpers
  // ---------------------------------------------------------------------------
  const ui = S.ui;

  function t(zh, en) {
    return ui.lang === 'en' ? en : zh;
  }

  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function send(obj) {
    try {
      fetch('/api', {
        method: 'POST',
        headers: { 'Content-Type': 'text/plain' },
        body: JSON.stringify(obj),
      }).catch(() => {});
    } catch (e) {
      console.log('send failed', e, obj);
    }
  }

  function formatDuration(ms) {
    if (ms == null) return '--';
    if (ms < 1000) return `${ms} ms`;
    return `${(ms / 1000).toFixed(1)} s`;
  }

  function statusOf(device) {
    if (device.status === 'ready') return 'ready';
    if (device.status === 'denied' || device.status === 'error') return 'failed';
    return device.ssh_open ? 'pending' : 'nossh';
  }

  function statusLabel(cls) {
    switch (cls) {
      case 'ready': return t('已验证', 'Verified');
      case 'failed': return t('验证失败', 'Failed');
      case 'pending': return t('待验证', 'Unverified');
      default: return t('无 SSH', 'No SSH');
    }
  }

  function kindLabel(kind) {
    switch (kind) {
      case 'raspberry_pi': return 'Raspberry Pi';
      case 'jetson': return 'NVIDIA Jetson';
      case 'computer': return t('计算机', 'Computer');
      default: return t('未知设备', 'Unknown Device');
    }
  }

  function ifaceIcon(iface) {
    if (iface === 'wifi') return 'wifi';
    if (iface === 'ethernet') return 'ethernet';
    if (iface === 'docker') return 'container';
    return 'network';
  }

  function splitUsernames(text) {
    const seen = [];
    String(text || '').split(/[,，;；\n]/).forEach(part => {
      const name = part.trim();
      if (name && !seen.includes(name)) seen.push(name);
    });
    return seen;
  }

  function selectedNetwork() {
    const s = S.state;
    return s && s.networks ? s.networks.find(n => n.id === s.selected_network) : null;
  }

  function isBusy() {
    const s = S.state;
    return s && (s.is_scanning || s.is_verifying || s.is_connecting);
  }

  function filteredDevices() {
    const s = S.state;
    const q = ui.search.trim().toLowerCase();
    return (s.devices || []).filter(d => {
      if (ui.filter === 'ssh' && !d.ssh_open) return false;
      if (ui.filter === 'verified' && d.status !== 'ready') return false;
      if (ui.filter === 'failed' && !(d.status === 'denied' || d.status === 'error')) return false;
      if (q) {
        const hay = [d.ip, d.name, d.banner || '', d.note || '', d.verified_username || ''].join(' ').toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }

  function pushToast(tone, text) {
    const id = ++ui.toastId;
    ui.toasts.push({ id, tone, text });
    if (ui.toasts.length > 4) ui.toasts.shift();
    setTimeout(() => {
      const index = ui.toasts.findIndex(item => item.id === id);
      if (index >= 0) {
        ui.toasts.splice(index, 1);
        render();
      }
    }, 4500);
  }

  function copyIp(ip) {
    const done = () => {
      pushToast('success', `${t('已复制 IP', 'Copied IP')}: ${ip}`);
      render();
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(ip).then(done).catch(() => fallbackCopy(ip, done));
    } else {
      fallbackCopy(ip, done);
    }
  }

  function fallbackCopy(text, done) {
    const area = document.createElement('textarea');
    area.value = text;
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    try { document.execCommand('copy'); } catch (e) { /* ignore */ }
    document.body.removeChild(area);
    done();
  }

  // ---------------------------------------------------------------------------
  // Header
  // ---------------------------------------------------------------------------
  function statusPill(s) {
    let busy = false;
    let label = t('就绪', 'Ready');
    if (s.is_scanning) {
      busy = true;
      const p = s.scan_progress;
      const pct = p && p[1] > 0 ? Math.round((p[0] / p[1]) * 100) : null;
      label = pct != null ? `${t('扫描中', 'Scanning')} ${pct}%` : t('扫描中…', 'Scanning…');
    } else if (s.is_verifying) {
      busy = true;
      const p = s.verify_progress;
      label = p ? `${t('验证中', 'Verifying')} ${p[0]}/${p[1]}` : t('验证中…', 'Verifying…');
    } else if (s.is_connecting) {
      busy = true;
      label = s.connection_status || t('连接中…', 'Connecting…');
    } else if (s.is_refreshing) {
      busy = true;
      label = t('同步网卡…', 'Refreshing…');
    }
    return `<span id="status-pill" class="status-pill ${busy ? 'busy' : ''}"><span class="dot"></span><span id="status-pill-text">${esc(label)}</span></span>`;
  }

  function header(s) {
    const navBtn = (page, icon, label, count) => `
      <button class="${ui.page === page ? 'active' : ''}" data-act="page" data-page="${page}">
        ${ic(icon, 15)}<span>${esc(label)}</span>${count ? `<span class="count">${count}</span>` : ''}
      </button>`;
    return `
    <header class="app-header">
      <div class="brand">
        <div class="brand-logo">${ic('scan', 18)}</div>
        <span class="brand-name">LANScanner</span>
        <span class="brand-ver">0.9.1 · Fast</span>
      </div>
      <nav class="nav">
        ${navBtn('scan', 'scan', t('扫描', 'Scan'))}
        ${navBtn('history', 'history', t('历史', 'History'), s.history.length || '')}
        ${navBtn('credentials', 'key', t('凭据', 'Credentials'), s.credentials.length || '')}
      </nav>
      <div class="header-spacer"></div>
      ${statusPill(s)}
      ${updateButton(s)}
      <button class="icon-btn" data-act="help-open" title="${t('帮助', 'Help')}">${ic('help', 18)}</button>
      <button class="icon-btn" data-act="lang" title="中文 / English">${ic('languages', 18)}</button>
      <button class="icon-btn" data-act="theme" title="${t('切换主题', 'Toggle theme')}">${ic(ui.theme === 'dark' ? 'sun' : 'moon', 18)}</button>
      <div class="win-controls">
        <button class="win-btn" data-act="win-min" title="${t('最小化', 'Minimize')}" aria-label="Minimize">${ic('win-min', 14, 1.6)}</button>
        <button class="win-btn" data-act="win-max" title="${t('最大化 / 还原', 'Maximize / Restore')}" aria-label="Maximize">${ic('win-max', 13, 1.6)}</button>
        <button class="win-btn close" data-act="win-close" title="${t('关闭', 'Close')}" aria-label="Close">${ic('x', 16)}</button>
      </div>
    </header>`;
  }

  function updateButton(s) {
    const u = s.update || {};
    const checking = u.status === 'checking';
    const downloading = u.status === 'downloading';
    const hasUpdate = u.status === 'available';
    const title = hasUpdate
      ? t(`发现新版本 v${u.latest || ''}`, `Update available: v${u.latest || ''}`)
      : t('检查更新', 'Check for updates');
    const icon = checking || downloading
      ? '<span class="spinner" style="width:15px;height:15px"></span>'
      : ic('cloud-download', 18);
    return `<button class="icon-btn update-btn ${hasUpdate ? 'has-update' : ''}" data-act="check-update" title="${esc(title)}">
      ${icon}${hasUpdate ? '<span class="update-dot"></span>' : ''}
    </button>`;
  }

  // ---------------------------------------------------------------------------
  // Scan page
  // ---------------------------------------------------------------------------
  function adapterField(s) {
    const network = selectedNetwork();
    const refreshing = !!s.is_refreshing;
    const disabled = isBusy() || refreshing;
    const open = ui.openDropdown === 'adapter' && !disabled;
    const label = network
      ? `${network.name} · ${network.ip_range}`
      : (refreshing ? t('正在检测网卡…', 'Detecting adapters…') : t('选择网卡…', 'Select adapter…'));
    const menu = open ? `
      <div class="dropdown-menu" data-dd-menu="adapter">
        ${(s.networks || []).map(n => `
          <button class="dropdown-item ${n.id === s.selected_network ? 'selected' : ''}" data-act="net" data-id="${esc(n.id)}">
            <span class="di-icon">${ic(ifaceIcon(n.iface), 15)}</span>
            <span class="di-main">
              <div class="di-title">${esc(n.name)}</div>
              <div class="di-sub">${esc(n.ip_range)} · ${esc(n.local_ip)}</div>
            </span>
            ${n.id === s.selected_network ? `<span class="di-check">${ic('check', 14)}</span>` : ''}
          </button>`).join('') || `<div class="dropdown-item"><span class="di-sub">${t('未发现可用网卡', 'No adapters found')}</span></div>`}
      </div>` : '';
    return `
      <div class="field span-4">
        <label>${t('网卡', 'Adapter')}</label>
        <div class="adapter-row">
          <div class="dropdown-anchor">
            <button class="control select-btn ${open ? 'open' : ''} ${disabled ? 'disabled' : ''}" data-act="dd" data-dd="adapter" title="${esc(label)}">
              <span class="lead">${ic(network ? ifaceIcon(network.iface) : 'wifi', 15)}</span>
              <span class="val ${network ? '' : 'placeholder'}">${esc(label)}</span>
              <span class="chev">${ic('chevron-down', 14)}</span>
            </button>
            ${menu}
          </div>
          <button class="control refresh-btn ${refreshing ? 'spinning' : ''}" data-act="refresh-net"
            title="${t('刷新网卡', 'Refresh adapters')}" aria-label="${t('刷新网卡', 'Refresh adapters')}" ${disabled ? 'disabled' : ''}>
            ${ic('refresh', 16)}
          </button>
        </div>
      </div>`;
  }

  function userDropdown(s) {
    if (ui.openDropdown !== 'user') return '';
    const selected = splitUsernames(s.username);
    const creds = s.credentials || [];
    const allSelected = creds.length > 0 && creds.every(c => selected.includes(c.username));
    const items = creds.map(c => {
      const active = selected.includes(c.username);
      return `
      <button class="dropdown-item ${active ? 'selected' : ''}" data-act="user" data-username="${esc(c.username)}">
        <span class="di-icon">${active ? ic('check', 14) : ic('key', 14)}</span>
        <span class="di-main">
          <div class="di-title">${esc(c.username)}</div>
          <div class="di-sub">${c.has_password ? '•'.repeat(Math.min((c.password || '').length, 10)) : t('未保存密码', 'No password saved')}</div>
        </span>
        <span class="di-check" style="${active ? '' : 'visibility:hidden'}">${ic('check', 14)}</span>
      </button>`;
    }).join('') || `<div class="dropdown-item"><span class="di-sub">${t('还没有保存的凭据', 'No saved credentials')}</span></div>`;
    return `
      <div class="dropdown-menu right" data-dd-menu="user">
        ${creds.length > 1 ? `<div class="dropdown-item" style="cursor:default"><span class="di-main"><div class="di-sub">${t('点击可多选，再次点击取消', 'Click to multi-select, click again to remove')}</div></span></div>` : ''}
        ${items}
        <div class="dropdown-foot">
          ${creds.length > 1 ? `
          <button class="dropdown-item" data-act="user-all">
            <span class="di-icon">${ic(allSelected ? 'x' : 'check', 14)}</span>
            <span class="di-main"><div class="di-title">${allSelected ? t('清空所选', 'Clear selection') : t('全选', 'Select all')}</div></span>
          </button>` : ''}
          <button class="dropdown-item" data-act="page" data-page="credentials">
            <span class="di-icon">${ic('key', 14)}</span>
            <span class="di-main"><div class="di-title">${t('管理凭据', 'Manage credentials')}</div></span>
            <span class="di-check">${ic('chevron-right', 14)}</span>
          </button>
        </div>
      </div>`;
  }

  function actionPanel(s) {
    const scanning = s.is_scanning;
    const verifying = s.is_verifying;
    const connecting = s.is_connecting;
    let pct = 0;
    if (scanning) {
      const p = s.scan_progress;
      pct = p && p[1] > 0 ? Math.round((p[0] / p[1]) * 100) : 0;
    } else if (s.has_scanned) {
      pct = 100;
    }
    const circ = 2 * Math.PI * 26;
    const offset = circ * (1 - Math.max(0, Math.min(1, pct / 100)));

    let title = t('准备就绪', 'Ready to scan');
    let sub = `${t('端口', 'Ports')} ${s.ports || '22'} · ${t('并发', 'Workers')} ${s.concurrency || '512'}`;
    if (scanning) {
      title = pct > 0 ? `${t('正在扫描', 'Scanning')} ${pct}%` : t('正在扫描…', 'Scanning…');
      const p = s.scan_progress;
      if (p && p[1] > 0) sub = `${p[0]} / ${p[1]} · ${t('端口', 'Ports')} ${s.ports} · ${t('并发', 'Workers')} ${s.concurrency}`;
    } else if (verifying) {
      const p = s.verify_progress;
      title = p ? `${t('正在验证', 'Verifying')} ${p[0]}/${p[1]}` : t('正在验证…', 'Verifying…');
      sub = t('正在校验 SSH 凭据', 'Checking SSH credentials');
    } else if (connecting) {
      title = t('正在连接…', 'Connecting…');
      sub = s.connection_status || '';
    } else if (s.is_refreshing) {
      title = t('同步网卡…', 'Refreshing adapters…');
    }

    const sshReady = (s.devices || []).filter(d => d.ssh_open).length;
    const canVerify = s.has_scanned && !scanning && !verifying && !connecting && sshReady > 0 && (s.username || '').trim().length > 0;
    const canStart = scanning || (!verifying && !connecting && !s.is_refreshing && (s.networks || []).length > 0);

    const startLabel = scanning ? t('停止扫描', 'Stop scan') : t('开始扫描', 'Start scan');
    const startIcon = scanning ? `<span class="spinner"></span>` : ic('zap', 16);

    return `
      <div class="action-panel">
        <div class="ap-top">
          <div style="min-width:0">
            <div class="ap-eyebrow">${t('扫描控制', 'Scan control')}</div>
            <div class="ap-title" id="ap-title">${esc(title)}</div>
            <div class="ap-sub" id="ap-sub">${esc(sub)}</div>
          </div>
          <div class="ring">
            <svg width="62" height="62" viewBox="0 0 62 62">
              <circle class="ring-track" cx="31" cy="31" r="26" fill="none" stroke-width="5"></circle>
              <circle id="ap-ring-fill" class="ring-fill" cx="31" cy="31" r="26" fill="none" stroke-width="5"
                stroke-dasharray="${circ.toFixed(1)}" stroke-dashoffset="${offset.toFixed(1)}"></circle>
            </svg>
            <div class="ring-label" id="ap-ring-label">${scanning || s.has_scanned ? `${pct}%` : '—'}</div>
          </div>
        </div>
        <div class="ap-actions">
          <button class="btn-start ${scanning ? 'scanning' : ''}" data-act="${scanning ? 'cancel-scan' : 'start-scan'}" ${canStart ? '' : 'disabled'}>
            ${startIcon}<span>${startLabel}</span>
          </button>
          <button class="btn-verify" data-act="verify" title="${t('验证凭证', 'Verify credentials')}" ${canVerify ? '' : 'disabled'}>
            ${ic('zap', 16)}
          </button>
        </div>
      </div>`;
  }

  function scanCard(s) {
    const disabled = isBusy();
    const workersValue = (() => {
      const v = parseInt(s.concurrency, 10);
      return Number.isFinite(v) ? Math.max(16, Math.min(2048, v)) : 512;
    })();
    const workersPct = ((workersValue - 16) / (2048 - 16)) * 100;
    const userOpen = ui.openDropdown === 'user';

    return `
      <section class="card scan-card">
        <div class="form-grid">
          ${adapterField(s)}
          <div class="field span-5">
            <label>${t('目标网段', 'Target subnet')}</label>
            <div class="control ${disabled ? 'disabled' : ''}">
              <span class="lead">${ic('radar', 15)}</span>
              <input data-field="target" data-fid="target" value="${esc(s.target)}" placeholder="192.168.1.0/24" spellcheck="false" ${disabled ? 'disabled' : ''} />
            </div>
          </div>
          <div class="field span-3">
            <label>${t('端口', 'Ports')}</label>
            <div class="control ${disabled ? 'disabled' : ''}">
              <input data-field="ports" data-fid="ports" value="${esc(s.ports)}" placeholder="22" spellcheck="false" ${disabled ? 'disabled' : ''} />
            </div>
          </div>
          <div class="field span-5">
            <label>${t('用户名（点箭头多选，也可手输）', 'Username (pick from arrow or type)')}</label>
            <div class="dropdown-anchor">
              <div class="control ${disabled ? 'disabled' : ''}" style="padding-right:4px">
                <span class="lead">${ic('key', 15)}</span>
                <input data-field="username" data-fid="username" value="${esc(s.username)}" placeholder="root" spellcheck="false" autocomplete="off" ${disabled ? 'disabled' : ''} />
                <button class="chev-btn" data-act="dd" data-dd="user" title="${t('选择已保存的凭据', 'Pick a saved credential')}">${ic(userOpen ? 'chevron-up' : 'chevron-down', 15)}</button>
              </div>
              ${userDropdown(s)}
            </div>
          </div>
          <div class="field span-4">
            <label>${t('密码（逗号分隔）', 'Password (comma-separated)')}</label>
            <div class="control ${disabled ? 'disabled' : ''}">
              <span class="lead">${ic('lock', 15)}</span>
              <input type="password" data-field="password" data-fid="password" value="${esc(s.password)}" placeholder="password" autocomplete="off" ${disabled ? 'disabled' : ''} />
            </div>
          </div>
          <div class="field span-3">
            <div class="workers-head">
              <label>${t('并发', 'Workers')}</label>
              <span class="num" id="workers-num">${esc(s.concurrency || '512')}</span>
            </div>
            <div class="range-wrap">
              <input type="range" id="workers-range" min="16" max="2048" step="16" value="${workersValue}" style="--pct:${workersPct}%" ${disabled ? 'disabled' : ''} />
            </div>
          </div>

        </div>
        ${actionPanel(s)}
      </section>`;
  }

  function statsRow(s) {
    const tile = (cls, icon, label, value, unit) => `
      <div class="card stat-tile">
        <div class="stat-icon ${cls}">${ic(icon, 19)}</div>
        <div class="stat-body">
          <div class="stat-label">${label}</div>
          <div class="stat-value"><b>${value}</b>${unit ? `<span>${unit}</span>` : ''}</div>
        </div>
      </div>`;
    let rateUnit = '';
    if (s.elapsed_ms != null && s.elapsed_ms > 0 && s.total_targets != null && s.total_targets > 0) {
      const rate = Math.round((s.total_targets * 1000) / s.elapsed_ms);
      rateUnit = rate >= 1000 ? `· ${(rate / 1000).toFixed(1)}k/s` : `· ${rate}/s`;
    }
    return `
      <section class="stats-row">
        ${tile('blue', 'server', t('在线主机', 'Online hosts'), s.online_count, t('台', 'devices'))}
        ${tile('green', 'activity', t('平均延迟', 'Avg latency'), s.avg_latency != null ? s.avg_latency : '--', 'ms')}
        ${tile('amber', 'clock', t('扫描耗时', 'Duration'), s.elapsed_ms != null ? esc(formatDuration(s.elapsed_ms)) : '--', rateUnit)}
        ${tile('violet', 'target', t('扫描目标', 'Targets'), s.total_targets != null ? s.total_targets : '--', t('个', 'probes'))}
      </section>`;
  }

  function resultsHead(s) {
    const devices = s.devices || [];
    const total = devices.length;
    const ssh = devices.filter(d => d.ssh_open).length;
    const verified = devices.filter(d => d.status === 'ready').length;
    const failed = devices.filter(d => d.status === 'denied' || d.status === 'error').length;
    const shown = filteredDevices().length;

    const segBtn = (key, label, count) => `
      <button class="${ui.filter === key ? 'active' : ''}" data-act="filter" data-f="${key}">${label}${count != null ? `<span class="n">${count}</span>` : ''}</button>`;

    let diff = '';
    const c = s.comparison;
    if (c) {
      if (!c.has_diff) {
        diff = `<span class="diff-chip neutral">${ic('check', 12)} ${t('与上次一致', 'Same as last scan')}</span>`;
      } else {
        if (c.new > 0) diff += `<span class="diff-chip green">${t('新增', 'New')} +${c.new}</span>`;
        if (c.gone > 0) diff += `<span class="diff-chip red">${t('消失', 'Gone')} -${c.gone}</span>`;
        if (c.changed > 0) diff += `<span class="diff-chip amber">${t('变化', 'Changed')} ${c.changed}</span>`;
      }
    }

    return `
      <div class="results-head">
        <h2>${t('发现的主机', 'Discovered hosts')}</h2>
        ${s.has_scanned ? `<span class="count-badge">${shown === total ? total : `${shown}/${total}`}</span>` : ''}
        ${diff}
        <div class="grow"></div>
        ${s.has_scanned ? `
          <div class="seg">
            ${segBtn('all', t('全部', 'All'), total)}
            ${segBtn('ssh', 'SSH', ssh)}
            ${segBtn('verified', t('验证成功', 'Verified'), verified)}
            ${segBtn('failed', t('失败', 'Failed'), failed)}
          </div>` : ''}
        <div class="search-box">
          ${ic('search', 14)}
          <input data-field="search" data-fid="search" value="${esc(ui.search)}" placeholder="${t('搜索设备…', 'Search devices…')}" spellcheck="false" />
          ${ui.search ? `<button class="clear" data-act="clear-search">${ic('x', 12)}</button>` : ''}
        </div>
        <button class="icon-btn soft" data-act="export" title="${t('导出 CSV', 'Export CSV')}">${ic('download', 16)}</button>
      </div>`;
  }

  function deviceCard(s, d) {
    const cls = statusOf(d);
    const iconName = 'terminal';
    const ipParts = [d.ip];
    const portChip = d.port ? `<span class="chip grey">:${d.port}</span>` : '';
    const diffChip = d.diff === 'new' ? `<span class="chip green">${t('新增', 'New')}</span>`
      : d.diff === 'changed' ? `<span class="chip amber">${t('变化', 'Changed')}</span>` : '';
    const credChip = (d.status === 'ready' && d.verified_username)
      ? `<span class="chip green" title="${t('匹配的凭据', 'Matched credential')}">${ic('key', 10)} ${esc(d.verified_username)}${d.verified_password ? ` / ${esc(d.verified_password)}` : ''}</span>`
      : '';
    const nameLine = [d.name && d.name !== d.ip ? esc(d.name) : '', diffChip, credChip].filter(Boolean).join('');
    const banner = d.banner && d.banner.trim() ? esc(d.banner.trim()) : t('未获取到 SSH Banner', 'No SSH banner captured');
    const noteChip = d.note && d.note.trim()
      ? `<span class="dc-note" title="${esc(d.note)}">${ic('pencil', 11)} ${esc(d.note.trim())}</span>` : '';
    const latClass = d.latency != null ? (d.latency <= 20 ? 'fast' : d.latency <= 80 ? 'med' : 'slow') : '';
    const latency = d.latency != null
      ? `<span class="dc-latency ${latClass}">${ic('activity', 12)} ${d.latency} ms</span>`
      : `<span class="dc-latency" style="opacity:.55">${ic('activity', 12)} --</span>`;
    return `
      <article class="card device-card">
        <div class="dc-top">
          <div class="dc-icon ${cls}">${ic(iconName, 18)}</div>
          <div class="dc-title">
            <div class="dc-ip-line"><span class="dc-ip">${esc(d.ip)}</span>${portChip}</div>
            ${nameLine ? `<div class="dc-name">${nameLine}</div>` : `<div class="dc-name">${esc(kindLabel(d.kind))}</div>`}
          </div>
          <span class="status-pill sm ${cls}"><span class="dot"></span>${statusLabel(cls)}</span>
        </div>
        <div class="dc-banner" title="${banner}">${banner}</div>
        <div class="dc-meta">${noteChip}</div>
        <div class="dc-foot">
          ${latency}
          <div class="dc-actions">
            <button class="mini-btn" data-act="copy" data-ip="${esc(d.ip)}" title="${t('复制 IP', 'Copy IP')}">${ic('copy', 12)} ${t('复制', 'Copy')}</button>
            <button class="mini-btn" data-act="launch" data-ip="${esc(d.ip)}" data-tool="shell" ${d.ssh_open && !isBusy() ? '' : 'disabled'} title="${t('打开终端', 'Open terminal')}">${ic('terminal', 12)} ${t('终端', 'Terminal')}</button>
            <button class="mini-btn icon" data-act="detail" data-ip="${esc(d.ip)}" title="${t('查看详情', 'View details')}">${ic('chevron-right', 14)}</button>
          </div>
        </div>
      </article>`;
  }

  function emptyState(icon, title, desc, extra = '', warn = false) {
    return `
      <div class="card empty-card">
        <div class="empty-art ${warn ? 'warn' : ''}">${ic(icon, 28)}</div>
        <div class="empty-title">${esc(title)}</div>
        <div class="empty-desc">${desc}</div>
        ${extra}
      </div>`;
  }

  function devicesArea(s) {
    const devices = filteredDevices();
    if (s.is_scanning && (s.devices || []).length === 0) {
      const p = s.scan_progress;
      const pct = p && p[1] > 0 ? Math.round((p[0] / p[1]) * 100) : 0;
      const pText = p && p[1] > 0 ? `${p[0]} / ${p[1]} (${pct}%)` : t('正在探测主机…', 'Probing hosts…');
      return emptyState('radar', t('正在扫描局域网…', 'Scanning your LAN…'),
        `<span id="empty-scan-desc">${t('目标', 'Target')} ${esc(s.target)} · ${esc(pText)}</span>`,
        `<div style="width:260px;height:6px;border-radius:999px;background:var(--surface-3);overflow:hidden;margin-top:8px"><div id="empty-scan-bar" style="height:100%;width:${pct}%;border-radius:999px;background:var(--panel-grad);transition:width .16s ease"></div></div>`);
    }
    if (!s.has_scanned) {
      if (s.is_refreshing) {
        return emptyState('refresh', t('正在同步网卡…', 'Refreshing adapters…'), t('稍等片刻，正在读取本机网络接口。', 'Reading local network interfaces.'));
      }
      return emptyState('radar', t('尚未进行扫描', 'No scan yet'),
        t('选择网卡与目标网段后点击「开始扫描」，发现的局域网主机会实时显示在这里。', 'Pick an adapter and target subnet, then click “Start scan”. Discovered hosts will appear here.'));
    }
    if ((s.devices || []).length === 0) {
      return emptyState('search', t('这个网段没有发现在线主机', 'No online hosts found in this subnet'),
        t('确认目标网段是否正确、设备是否与本机在同一网络。', 'Check the target subnet and make sure devices are on the same network.'), '', true);
    }
    if (devices.length === 0) {
      return emptyState('search', t('没有符合条件的设备', 'No matching devices'),
        t('试试清空搜索关键词或切换筛选条件。', 'Try clearing the search or switching the filter.'), '', true);
    }
    return `<section class="device-grid">${devices.map(d => deviceCard(s, d)).join('')}</section>`;
  }

  function logCard(s) {
    const logs = s.logs || [];
    const body = ui.logOpen ? `
      <div class="log-body" id="log-body">
        ${logs.length === 0
          ? `<div class="log-empty">${t('暂无日志，开始扫描后会在这里实时记录', 'No logs yet. Scan activity will appear here.')}</div>`
          : logs.map(line => `<div class="log-line ${esc(line.tone)}"><span class="t">${esc(line.time)}</span><span class="d"></span><span class="m">${esc(line.text)}</span></div>`).join('')}
      </div>` : '';
    return `
      <section class="card log-card">
        <div class="log-head">
          <span style="color:var(--accent)">${ic('terminal', 15)}</span>
          <span class="title">${t('运行日志', 'Run log')}</span>
          <span class="count">${logs.length} ${t('条', 'entries')}</span>
          <span class="grow"></span>
          <button class="icon-btn" data-act="toggle-log" title="${t('展开/收起', 'Toggle')}">${ic(ui.logOpen ? 'chevron-down' : 'chevron-up', 16)}</button>
        </div>
        ${body}
      </section>`;
  }

  function historyBanner(s) {
    const v = s.viewing_history;
    if (!v) return '';
    return `
      <section class="card" style="display:flex;align-items:center;gap:10px;padding:11px 16px;background:var(--accent-soft);border-color:var(--accent-border)">
        <span style="color:var(--accent)">${ic('history', 16)}</span>
        <span style="flex:1;font-size:12.5px;color:var(--accent);font-weight:600">${t('正在查看历史快照', 'Viewing historical snapshot')} · ${esc(v.title)} · ${v.device_count} ${t('台设备', 'devices')}</span>
        <button class="btn-sm soft" data-act="exit-history">${ic('arrow-left', 13)} ${t('返回实时结果', 'Back to live')}</button>
      </section>`;
  }

  function scanPage(s) {
    return `
      ${historyBanner(s)}
      ${scanCard(s)}
      ${statsRow(s)}
      ${resultsHead(s)}
      ${devicesArea(s)}
      ${logCard(s)}`;
  }

  // ---------------------------------------------------------------------------
  // History page
  // ---------------------------------------------------------------------------
  function historyPage(s) {
    const entries = s.history || [];
    const head = `
      <div class="page-head">
        <div>
          <h1>${t('扫描历史', 'Scan history')}</h1>
          <div class="sub">${t(`共 ${entries.length} 条记录 · 自动保留最近 30 次扫描`, `${entries.length} records · keeps the latest 30 scans`)}</div>
        </div>
        <div class="grow"></div>
        ${s.viewing_history ? `<button class="btn-sm soft" data-act="exit-history">${ic('arrow-left', 13)} ${t('返回实时结果', 'Back to live')}</button>` : ''}
      </div>`;
    if (entries.length === 0) {
      return head + emptyState('history', t('还没有扫描记录', 'No scan history yet'),
        t('完成一次扫描后，结果会自动保存在这里，方便对比网络变化。', 'Run a scan and the results will be saved here automatically for later comparison.'));
    }
    const rows = entries.map(entry => `
      <div class="hist-row">
        <div class="hist-time">
          <div class="cal">${ic('clock', 17)}</div>
          <div class="hist-main">
            <div class="hist-title">${esc(entry.time_text)}</div>
            <div class="hist-sub">${esc(entry.network_name)}${entry.subnet ? ` · ${esc(entry.subnet)}` : ''} · ${esc(entry.duration_text)}</div>
          </div>
        </div>
        <div class="hist-chips">
          <span class="chip grey">${entry.device_count} ${t('台设备', 'devices')}</span>
          <span class="chip blue">SSH ${entry.ssh_count}</span>
          <span class="chip green">${t('已验证', 'Verified')} ${entry.verified_count}</span>
          ${entry.is_current ? `<span class="chip blue">${t('当前', 'Current')}</span>` : ''}
          ${entry.is_viewing ? `<span class="chip amber">${t('查看中', 'Viewing')}</span>` : ''}
        </div>
        <div class="grow"></div>
        <div class="hist-actions">
          <button class="btn-sm soft" data-act="hist-view" data-id="${esc(entry.id)}">${ic('search', 13)} ${t('查看', 'View')}</button>
          <button class="btn-sm danger" data-act="hist-delete" data-id="${esc(entry.id)}">${ic('trash', 13)} ${t('删除', 'Delete')}</button>
        </div>
      </div>`).join('');
    return head + `<section class="card list-card">${rows}</section>`;
  }

  // ---------------------------------------------------------------------------
  // Credentials page
  // ---------------------------------------------------------------------------
  function credentialsPage(s) {
    const creds = s.credentials || [];
    const busy = s.is_verifying || s.is_connecting;
    const editing = ui.editingUser;

    const head = `
      <div class="page-head">
        <div>
          <h1>${t('凭据管理', 'Credentials')}</h1>
          <div class="sub">${t('保存常用的 SSH 用户名与密码，扫描结束后会自动尝试验证。', 'Keep SSH usernames and passwords handy so scans can verify hosts automatically.')}</div>
        </div>
      </div>`;

    const rows = creds.length === 0
      ? `<div class="empty-card" style="padding:46px 20px">
          <div class="empty-art" style="background:var(--surface-2);color:var(--faint)">${ic('key', 26)}</div>
          <div class="empty-title">${t('还没有保存任何凭据', 'No credentials saved yet')}</div>
          <div class="empty-desc">${t('在右侧填写用户名和密码即可添加。', 'Add one with the form on the right.')}</div>
        </div>`
      : creds.map(c => {
          const isEditing = editing === c.username;
          const masked = c.has_password ? '•'.repeat(Math.min((c.password || '').length, 12)) : '';
          return `
            <div class="cred-row ${isEditing ? 'editing' : ''}">
              <div class="cred-avatar">${ic('key', 16)}</div>
              <div class="cred-main">
                <div class="cred-name">${esc(c.username)}</div>
                <div class="cred-pass">${c.has_password ? `${t('密码', 'Password')} ${masked}` : t('未保存密码', 'No password saved')}</div>
              </div>
              <div class="cred-actions">
                <button class="btn-sm ${isEditing ? 'ghost' : 'soft'}" data-act="${isEditing ? 'cred-cancel' : 'cred-edit'}" data-username="${esc(c.username)}" ${busy ? 'disabled' : ''}>
                  ${isEditing ? ic('x', 13) : ic('pencil', 13)} ${isEditing ? t('取消', 'Cancel') : t('编辑', 'Edit')}
                </button>
                ${c.can_delete ? `<button class="btn-sm danger" data-act="cred-del" data-id="${esc(c.id)}" data-username="${esc(c.username)}" ${busy ? 'disabled' : ''}>${ic('trash', 13)} ${t('删除', 'Delete')}</button>` : ''}
              </div>
            </div>
            ${isEditing ? `
              <div class="cred-edit-row">
                <div class="control" style="flex:1;background:var(--surface)">
                  ${ic('lock', 14)}
                  <input type="password" data-field="edit-pass" data-fid="edit-pass" value="${esc(ui.editPassword)}" placeholder="${t('输入新密码', 'New password')}" autocomplete="off" />
                </div>
                <button class="btn-sm primary" data-act="cred-save-edit" data-username="${esc(c.username)}" ${ui.editPassword.trim() ? '' : 'disabled'}>${ic('check', 13)} ${t('保存', 'Save')}</button>
              </div>` : ''}`;
        }).join('');

    const left = `
      <section class="card list-card">
        <div class="cred-list-head">
          <span class="title">${t('已保存的凭据', 'Saved credentials')}</span>
          <span class="count">${creds.length} ${t('个', 'saved')}</span>
        </div>
        ${rows}
      </section>`;

    const formTitle = editing ? `${t('编辑凭据', 'Edit credential')} · ${esc(editing)}` : t('添加新凭据', 'Add credential');
    const formHint = editing
      ? t('输入新密码后保存，原密码会被覆盖。', 'Enter a new password and save to replace the old one.')
      : t('用户名与密码会保存在本机配置中。', 'Saved locally in the app configuration.');
    const canAdd = !editing && ui.credUsername.trim().length > 0 && !creds.some(c => c.username === ui.credUsername.trim());

    const formCard = `
      <section class="card form-card">
        <div class="title">${formTitle}</div>
        <div class="hint">${formHint}</div>
        <div class="field">
          <label>${t('用户名', 'Username')}</label>
          <div class="control ${editing || busy ? 'disabled' : ''}">
            ${ic('key', 14)}
            ${editing
              ? `<input value="${esc(editing)}" disabled />`
              : `<input data-field="cred-user" data-fid="cred-user" value="${esc(ui.credUsername)}" placeholder="${t('用户名', 'Username')}" spellcheck="false" autocomplete="off" />`}
          </div>
        </div>
        <div class="field">
          <label>${editing ? t('新密码', 'New password') : t('密码（可选）', 'Password (optional)')}</label>
          <div class="control ${busy ? 'disabled' : ''}">
            ${ic('lock', 14)}
            <input type="password" data-field="${editing ? 'edit-pass' : 'cred-pass'}" data-fid="${editing ? 'edit-pass' : 'cred-pass'}" value="${esc(editing ? ui.editPassword : ui.credPassword)}" placeholder="${editing ? t('新密码', 'New password') : t('密码', 'Password')}" autocomplete="off" />
          </div>
        </div>
        <div style="display:flex;gap:8px;margin-top:2px">
          ${editing
            ? `<button class="btn-sm primary" data-act="cred-save-edit" data-username="${esc(editing)}" ${ui.editPassword.trim() ? '' : 'disabled'}>${ic('check', 13)} ${t('保存新密码', 'Save password')}</button>
               <button class="btn-sm ghost" data-act="cred-cancel">${t('取消', 'Cancel')}</button>`
            : `<button class="btn-sm primary" data-act="cred-add" ${canAdd && !busy ? '' : 'disabled'}>${ic('plus', 13)} ${t('保存凭据', 'Save credential')}</button>`}
        </div>
      </section>`;

    const rustdesk = `
      <section class="card form-card">
        <div class="switch-row">
          <div class="text">
            <div class="title">${t('RustDesk 凭证（可选）', 'RustDesk credential (optional)')}</div>
            <div class="hint" style="margin-top:2px">${t('通过 IP 直连时自动带上 RustDesk 密码。', 'Pass the RustDesk password automatically on direct IP connections.')}</div>
          </div>
          <button class="switch ${s.vnc_enabled ? 'on' : ''}" data-act="toggle-vnc" ${busy ? 'disabled' : ''}></button>
        </div>
        ${s.vnc_enabled ? `
          <div class="field">
            <label>${t('RustDesk 密码（可选）', 'RustDesk password (optional)')}</label>
            <div class="control ${busy ? 'disabled' : ''}">
              ${ic('lock', 14)}
              <input type="password" data-field="vncpass" data-fid="vncpass" value="${esc(s.vnc_password)}" placeholder="${t('RustDesk 密码', 'RustDesk password')}" autocomplete="off" />
            </div>
          </div>` : ''}
      </section>`;

    return head + `
      <div class="cred-grid">
        ${left}
        <div class="side-col">${formCard}${rustdesk}</div>
      </div>`;
  }

  // ---------------------------------------------------------------------------
  // Overlays: drawer, modals, toasts
  // ---------------------------------------------------------------------------
  function drawer(s) {
    if (!ui.drawerIp) return '';
    const d = (s.devices || []).find(item => item.ip === ui.drawerIp);
    if (!d) return '';
    const cls = statusOf(d);
    const anim = ui.drawerAnimFor === d.ip;
    const busy = isBusy();
    const launchers = [
      { key: 'shell', label: 'Shell', icon: 'terminal', color: '#7c3aed', bg: 'rgba(124,58,237,.12)' },
      { key: 'vscode', label: 'VS Code', icon: 'code', color: '#2563eb', bg: 'rgba(37,99,235,.12)' },
      { key: 'rdp', label: 'RDP', icon: 'screen-share', color: '#0284c7', bg: 'rgba(2,132,199,.12)', hint: t('使用当前用户名/密码通过 Windows 远程桌面连接（mstsc）', 'Connect with Windows Remote Desktop (mstsc) using the current username/password') },
      { key: 'vnc', label: 'VNC', icon: 'monitor', color: '#059669', bg: 'rgba(5,150,105,.12)' },
      { key: 'mobaxterm', label: 'MobaXterm', icon: 'laptop', color: '#ea580c', bg: 'rgba(234,88,12,.12)' },
      { key: 'docker', label: 'Docker', icon: 'container', color: '#0891b2', bg: 'rgba(8,145,178,.12)' },
      { key: 'rustdesk', label: 'RustDesk', icon: 'desktop', color: '#4f46e5', bg: 'rgba(79,70,229,.12)' },
      { key: 'web', label: 'Web', icon: 'globe', color: '#0d9488', bg: 'rgba(13,148,136,.12)', anyHost: true, hint: t('在浏览器中打开此设备的 Web 后台', 'Open device web UI in browser') },
    ];
    const pendingHere = ui.pendingLauncher && ui.pendingLauncher.ip === d.ip ? ui.pendingLauncher.tool : null;
    const activeKey = pendingHere || (s.active_launcher && s.active_launcher.ip === d.ip ? s.active_launcher.key : null);
    const noteValue = ui.noteDraftIp === d.ip && ui.noteDraft != null ? ui.noteDraft : (d.note || '');
    const cred = d.verified_username ? `${d.verified_username}${d.verified_password ? ` / ${d.verified_password}` : ''}` : '--';

    return `
      <div class="backdrop drawer-pos ${anim ? 'anim' : ''}" data-act="backdrop" data-target="drawer">
        <aside class="drawer" data-stop="1">
          <div class="drawer-head">
            <div class="dc-icon ${cls}">${ic('terminal', 18)}</div>
            <div style="flex:1;min-width:0">
              <div class="detail-ip">${esc(d.ip)}${d.port ? ` <span class="chip grey" style="vertical-align:middle">:${d.port}</span>` : ''}</div>
              <div class="detail-name">${esc(d.name && d.name !== d.ip ? d.name : kindLabel(d.kind))}</div>
            </div>
            <button class="icon-btn soft" data-act="copy" data-ip="${esc(d.ip)}" title="${t('复制 IP', 'Copy IP')}">${ic('copy', 15)}</button>
            <button class="icon-btn" data-act="close-drawer" title="${t('关闭', 'Close')}">${ic('x', 18)}</button>
          </div>
          <div class="drawer-body">
            <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap">
              <span class="status-pill sm ${cls}"><span class="dot"></span>${statusLabel(cls)}</span>
              ${d.diff === 'new' ? `<span class="chip green">${t('新增', 'New')}</span>` : ''}
              ${d.diff === 'changed' ? `<span class="chip amber">${t('变化', 'Changed')}</span>` : ''}
            </div>
            <div class="info-grid">
              <div class="info-cell"><div class="k">SSH ${t('端口', 'port')}</div><div class="v">${d.port ? `:${d.port}` : '--'}</div></div>
              <div class="info-cell"><div class="k">${t('延迟', 'Latency')}</div><div class="v">${d.latency != null ? `${d.latency} ms` : '--'}</div></div>
              <div class="info-cell"><div class="k">${t('匹配凭据', 'Matched credential')}</div><div class="v" style="color:${d.verified_username ? 'var(--success-text)' : 'var(--muted)'}">${esc(cred)}</div></div>
              <div class="info-cell"><div class="k">MAC</div><div class="v mono">${d.mac ? esc(d.mac) : '--'}</div></div>
            </div>
            <div>
              <div class="section-label">SSH Banner</div>
              <div class="banner-box">${d.banner ? esc(d.banner) : t('未获取到 SSH Banner', 'No SSH banner captured')}</div>
            </div>
            <div>
              <div class="section-label">${t('设备备注', 'Note')}</div>
              <textarea class="note-area" data-field="note" data-fid="note" data-ip="${esc(d.ip)}" placeholder="${t('添加备注，例如：客厅树莓派', 'Add a note, e.g. Living-room Raspberry Pi')}">${esc(noteValue)}</textarea>
            </div>
            <div>
              <div class="section-label">${t('快速连接', 'Quick connect')}</div>
              <div class="launcher-grid">
                ${launchers.map(l => `
                  <button class="launcher ${activeKey === l.key ? 'active' : ''}" data-act="${l.key === 'web' ? 'open-web' : 'launch'}" data-ip="${esc(d.ip)}" data-port="${d.port || ''}" data-tool="${l.key}" ${(busy || (!l.anyHost && !d.ssh_open)) ? 'disabled' : ''}${l.hint ? ` title="${esc(l.hint)}"` : ''}>
                    <span class="l-ico" style="color:${l.color};background:${l.bg}">${ic(l.icon, 16)}</span>
                    <span>${activeKey === l.key ? t('连接中…', 'Connecting…') : l.label}</span>
                  </button>`).join('')}
              </div>
            </div>
          </div>
        </aside>
      </div>`;
  }

  function updateModal(s) {
    if (!ui.updateOpen) return '';
    const u = s.update || {};
    const status = u.status || 'idle';
    const current = u.current || '';
    const latest = u.latest || '';
    const pageUrl = u.page_url || 'https://github.com/Warm-H/LANScanner/releases/latest';
    const repoIcon = ic('github', 14);
    const locked = status === 'downloading' || status === 'restarting';
    let body = '';

    if (status === 'checking') {
      body = `<div class="update-state"><span class="spinner"></span><span>${t('正在从 GitHub 检查更新（含内置加速源）…', 'Checking GitHub for updates (with built-in mirrors)…')}</span></div>`;
    } else if (status === 'downloading') {
      const total = u.total || 0;
      const got = u.downloaded || 0;
      const pct = total > 0 ? Math.max(0, Math.min(100, Math.round((got / total) * 100))) : 0;
      const mb = (value) => (value / 1048576).toFixed(2);
      const sizeText = total > 0 ? `${mb(got)} / ${mb(total)} MB` : `${mb(got)} MB`;
      body = `
        <div class="update-state"><span class="spinner"></span><span>${t('正在下载新版本', 'Downloading')} v${esc(latest)}…</span></div>
        <div class="update-source">${t('下载源', 'Source')}: ${esc(u.source || t('正在选择可用源…', 'Choosing a source…'))}</div>
        <div class="update-progress"><div class="update-progress-fill" style="width:${pct}%"></div></div>
        <div class="update-progress-text">${pct}% · ${sizeText}</div>`;
    } else if (status === 'restarting') {
      body = `<div class="update-state"><span class="spinner"></span><span>${t('更新已完成，正在重启应用…', 'Update installed, restarting…')}</span></div>`;
    } else if (status === 'available') {
      body = `
        <div class="update-versions">
          <span class="v-pill">${t('当前', 'Current')} v${esc(current)}</span>
          <span class="v-arrow">${ic('arrow-right', 14)}</span>
          <span class="v-pill latest">${t('最新', 'Latest')} v${esc(latest)}</span>
        </div>
        ${u.check_source ? `<div class="update-source">${t('检查源', 'Checked via')}: ${esc(u.check_source)}</div>` : ''}
        ${u.notes ? `<div class="update-notes">${esc(u.notes.trim())}</div>` : ''}
        <div class="update-actions">
          <button class="btn-sm primary" data-act="update-install" ${u.has_asset ? '' : 'disabled'}>${ic('cloud-download', 14)} ${t('下载并更新', 'Download & update')}</button>
          <button class="btn-sm soft" data-act="open-url" data-url="${esc(pageUrl)}">${repoIcon} ${t('打开发布页', 'Open release page')}</button>
          <div class="update-spacer"></div>
          <button class="btn-sm ghost" data-act="update-close">${t('稍后', 'Later')}</button>
        </div>`;
    } else if (status === 'up_to_date') {
      const remoteHint = latest ? ` · ${t('远端最新', 'Remote latest')} v${esc(latest)}` : '';
      body = `
        <div class="update-state ok">${ic('circle-check', 16)}<span>${t('当前已是最新版本', 'You are on the latest version')} v${esc(current)}${remoteHint}</span></div>
        ${u.check_source ? `<div class="update-source">${t('检查源', 'Checked via')}: ${esc(u.check_source)}</div>` : ''}
        <div class="update-actions">
          <button class="btn-sm soft" data-act="update-retry">${ic('refresh', 14)} ${t('重新检查', 'Check again')}</button>
          <div class="update-spacer"></div>
          <button class="btn-sm ghost" data-act="update-close">${t('关闭', 'Close')}</button>
        </div>`;
    } else if (status === 'error') {
      body = `
        <div class="update-state err">${ic('circle-alert', 16)}<span>${esc(u.error || t('检查更新失败', 'Update check failed'))}</span></div>
        <div class="update-actions">
          <button class="btn-sm primary" data-act="update-retry">${ic('refresh', 14)} ${t('重试', 'Retry')}</button>
          <button class="btn-sm soft" data-act="open-url" data-url="${esc(pageUrl)}">${repoIcon} ${t('打开发布页', 'Open release page')}</button>
          <div class="update-spacer"></div>
          <button class="btn-sm ghost" data-act="update-close">${t('关闭', 'Close')}</button>
        </div>`;
    } else {
      body = `
        <div class="update-state"><span>${t('当前版本', 'Current version')} v${esc(current)}</span></div>
        <div class="update-actions">
          <button class="btn-sm primary" data-act="update-retry">${ic('cloud-download', 14)} ${t('检查更新', 'Check for updates')}</button>
          <div class="update-spacer"></div>
          <button class="btn-sm ghost" data-act="update-close">${t('关闭', 'Close')}</button>
        </div>`;
    }

    const autoCheck = u.auto_check !== false;
    const lastChecked = u.last_checked_at
      ? `${t('上次自动/手动检查', 'Last checked')} ${esc(u.last_checked_at)}`
      : t('启动时及每 30 分钟静默检测新版本', 'Silently checks on startup and every 30 min');
    const autoRow = `
      <div class="update-auto-row">
        <div class="text">
          <div class="title">${t('自动检测更新', 'Auto-check for updates')}</div>
          <div class="sub">${lastChecked}</div>
        </div>
        <button class="switch ${autoCheck ? 'on' : ''}" data-act="update-toggle-auto" ${locked ? 'disabled' : ''} aria-label="Auto-check updates"></button>
      </div>`;

    return `
      <div class="backdrop center anim" data-act="backdrop" data-target="update">
        <div class="modal update-modal" data-stop="1">
          <div class="modal-head">
            <span style="color:var(--accent)">${ic('cloud-download', 18)}</span>
            <span class="title">${t('检查更新', 'Check for updates')}</span>
            <div class="grow"></div>
            ${locked ? '' : `<button class="icon-btn" data-act="update-close">${ic('x', 18)}</button>`}
          </div>
          <div class="modal-body">${body}${autoRow}</div>
        </div>
      </div>`;
  }

  function helpModal() {
    if (!ui.helpOpen) return '';
    const step = (num, text) => `<div class="help-step"><div class="num">${num}</div><div class="txt">${text}</div></div>`;
    return `
      <div class="backdrop center ${ui.helpAnim ? 'anim' : ''}" data-act="backdrop" data-target="help">
        <div class="modal" data-stop="1">
          <div class="modal-head">
            <span style="color:var(--accent)">${ic('help', 18)}</span>
            <span class="title">${t('使用指南', 'Quick guide')}</span>
            <div class="grow"></div>
            <button class="icon-btn" data-act="help-close">${ic('x', 18)}</button>
          </div>
          <div class="modal-body">
            ${step(1, t('选择要扫描的网卡，确认目标网段（CIDR 格式）、端口与并发数。', 'Pick an adapter and confirm the target subnet (CIDR), ports and worker count.'))}
            ${step(2, t('在「用户名」「密码」中填写 SSH 凭据（逗号分隔多个），也可点用户名右侧箭头选择已保存的凭据。', 'Fill in SSH credentials (comma-separated for multiple values), or pick a saved one from the arrow menu.'))}
            ${step(3, t('点击「开始扫描」。端口扫描完成后，填写了用户名的设备会自动尝试验证。', 'Click “Start scan”. Once the port sweep finishes, hosts with a username will be verified automatically.'))}
            ${step(4, t('点击设备卡片查看详情，在右侧面板一键启动 Shell、VS Code、RDP、VNC、MobaXterm、Docker 或 RustDesk。', 'Open a device to launch Shell, VS Code, RDP, VNC, MobaXterm, Docker or RustDesk from the detail panel.'))}
            <div class="help-tip">${t('RDP：调用 Windows 自带远程桌面（mstsc.exe），使用当前已验证或填写的用户名和密码自动登录；若目标 Windows 账户不同，远程桌面会提示重新输入。', 'RDP launches Windows Remote Desktop (mstsc.exe) with the verified or entered username and password. If the target Windows account differs, Remote Desktop will prompt for credentials.')}</div>
            <div class="help-tip">${t('RustDesk 直连：在「凭据」页打开 RustDesk 凭证并填写密码，目标设备需已运行 RustDesk 且开启 Direct IP（端口 21118）。', 'RustDesk direct IP: enable the RustDesk credential on the Credentials page. The target must run RustDesk with Direct IP (port 21118) enabled.')}</div>
            <button class="btn-sm soft" style="align-self:flex-start" data-act="open-url" data-url="https://github.com/Warm-H/LANScanner">${ic('github', 14)} GitHub</button>
          </div>
        </div>
      </div>`;
  }

  function dockerModal(s) {
    const docker = s.docker;
    if (!docker) return '';
    const selected = ui.dockerSelected || docker.selected;
    const rows = (docker.containers || []).map(c => `
      <div class="container-row ${c.id === selected ? 'selected' : ''}" data-act="docker-select" data-id="${esc(c.id)}">
        <div class="stat-icon blue" style="width:34px;height:34px;border-radius:10px">${ic('container', 16)}</div>
        <div style="flex:1;min-width:0">
          <div class="c-name">${esc(c.name)} <span class="chip ${c.is_running ? 'green' : 'grey'}">${esc(c.status)}</span></div>
          <div class="c-img">${esc(c.image)}</div>
        </div>
        ${c.id === selected ? `<span style="color:var(--accent)">${ic('circle-check', 18)}</span>` : ''}
      </div>`).join('') || `<div class="empty-desc">${t('没有找到容器', 'No containers found')}</div>`;
    return `
      <div class="backdrop center anim" data-act="backdrop" data-target="docker">
        <div class="modal" data-stop="1">
          <div class="modal-head">
            <span style="color:var(--accent)">${ic('container', 18)}</span>
            <span class="title">${t('选择 Docker 容器', 'Select a Docker container')} · ${esc(docker.ip)}</span>
            <div class="grow"></div>
            <button class="icon-btn" data-act="docker-close">${ic('x', 18)}</button>
          </div>
          <div class="modal-body">
            ${rows}
          </div>
          <div style="display:flex;justify-content:flex-end;gap:8px;padding:14px 20px;border-top:1px solid var(--border)">
            <button class="btn-sm ghost" data-act="docker-close">${t('取消', 'Cancel')}</button>
            <button class="btn-sm primary" data-act="docker-attach" ${selected && !s.is_connecting ? '' : 'disabled'}>${s.is_connecting ? `<span class="spinner"></span>` : ic('code', 13)} ${t('在 VS Code 中连接', 'Attach in VS Code')}</button>
          </div>
        </div>
      </div>`;
  }

  function toasts() {
    if (ui.toasts.length === 0) return '';
    return `<div class="toasts">${ui.toasts.map(item => {
      const iconName = item.tone === 'success' ? 'circle-check' : item.tone === 'error' ? 'circle-x' : item.tone === 'warning' ? 'circle-alert' : 'info';
      return `<div class="toast ${item.tone}"><span class="ti">${ic(iconName, 16)}</span><span>${esc(item.text)}</span></div>`;
    }).join('')}</div>`;
  }

  // ---------------------------------------------------------------------------
  // In-place DOM morphing (eliminates full-tree innerHTML flicker on updates)
  // ---------------------------------------------------------------------------
  function syncAttributes(oldEl, newEl) {
    const oldAttrs = oldEl.attributes;
    for (let i = oldAttrs.length - 1; i >= 0; i--) {
      const name = oldAttrs[i].name;
      if (!newEl.hasAttribute(name)) {
        oldEl.removeAttribute(name);
      }
    }
    const newAttrs = newEl.attributes;
    for (let i = 0; i < newAttrs.length; i++) {
      const { name, value } = newAttrs[i];
      if (oldEl.getAttribute(name) !== value) {
        oldEl.setAttribute(name, value);
      }
    }
    if (oldEl.tagName === 'INPUT' || oldEl.tagName === 'TEXTAREA') {
      const isFocused = document.activeElement === oldEl;
      if (oldEl.type === 'checkbox' || oldEl.type === 'radio') {
        if (oldEl.checked !== newEl.checked) oldEl.checked = newEl.checked;
      } else if (!isFocused && oldEl.value !== newEl.value) {
        oldEl.value = newEl.value;
      }
    }
  }

  function morphNode(oldNode, newNode) {
    if (oldNode.nodeType !== newNode.nodeType) {
      oldNode.replaceWith(newNode);
      return;
    }
    if (oldNode.nodeType === Node.TEXT_NODE) {
      if (oldNode.nodeValue !== newNode.nodeValue) {
        oldNode.nodeValue = newNode.nodeValue;
      }
      return;
    }
    if (oldNode.nodeType !== Node.ELEMENT_NODE) {
      return;
    }
    if (oldNode.tagName !== newNode.tagName || oldNode.namespaceURI !== newNode.namespaceURI) {
      oldNode.replaceWith(newNode);
      return;
    }
    // Skip re-diffing identical SVG icons; replace only when icon markup changed.
    if (oldNode.tagName === 'svg' || oldNode.namespaceURI === 'http://www.w3.org/2000/svg') {
      if (oldNode.outerHTML !== newNode.outerHTML) {
        oldNode.replaceWith(newNode);
      }
      return;
    }
    syncAttributes(oldNode, newNode);
    morphChildren(oldNode, newNode);
  }

  function morphChildren(oldParent, newParent) {
    const oldChildren = Array.from(oldParent.childNodes);
    const newChildren = Array.from(newParent.childNodes);
    const common = Math.min(oldChildren.length, newChildren.length);
    for (let i = 0; i < common; i++) {
      morphNode(oldChildren[i], newChildren[i]);
    }
    if (newChildren.length > oldChildren.length) {
      for (let i = oldChildren.length; i < newChildren.length; i++) {
        oldParent.appendChild(newChildren[i]);
      }
    } else if (oldChildren.length > newChildren.length) {
      for (let i = oldChildren.length - 1; i >= newChildren.length; i--) {
        oldChildren[i].remove();
      }
    }
  }

  // ---------------------------------------------------------------------------
  // Render
  // ---------------------------------------------------------------------------
  let renderScheduled = false;
  let lastLogCount = 0;

  function renderNow() {
    renderScheduled = false;
    const s = S.state;
    if (!s) return;
    const app = document.getElementById('app');
    document.body.dataset.theme = ui.theme;

    let page = '';
    if (ui.page === 'history') page = historyPage(s);
    else if (ui.page === 'credentials') page = credentialsPage(s);
    else page = scanPage(s);

    const html =
      header(s) +
      `<main id="main"><div class="page">${page}</div></main>` +
      `<div id="layer-drawer">${drawer(s)}</div>` +
      `<div id="layer-update">${updateModal(s)}</div>` +
      `<div id="layer-help">${helpModal()}</div>` +
      `<div id="layer-docker">${dockerModal(s)}</div>` +
      `<div id="layer-toasts">${toasts()}</div>`;

    const tpl = document.createElement('template');
    tpl.innerHTML = html;
    morphChildren(app, tpl.content);

    // Clear one-shot open animations so subsequent state pushes never replay them.
    if (ui.drawerAnimFor) ui.drawerAnimFor = null;
    if (ui.helpAnim) ui.helpAnim = false;

    const logCount = (s.logs || []).length;
    if (logCount !== lastLogCount) {
      lastLogCount = logCount;
      const logBody = document.getElementById('log-body');
      if (logBody) logBody.scrollTop = logBody.scrollHeight;
    }
  }

  function render() {
    if (renderScheduled) return;
    renderScheduled = true;
    requestAnimationFrame(renderNow);
  }

  // ---------------------------------------------------------------------------
  // State from backend
  // ---------------------------------------------------------------------------
  function applyDemo(s) {
    if (ui.demoInit || !s.demo) return;
    ui.demoInit = true;
    const scene = s.demo;
    if (scene.includes('dark')) ui.theme = 'dark';
    if (scene === 'history') ui.page = 'history';
    if (scene === 'credentials') ui.page = 'credentials';
    if (scene === 'detail') {
      const ready = (s.devices || []).find(d => d.status === 'ready') || (s.devices || [])[0];
      if (ready) { ui.drawerIp = ready.ip; ui.drawerAnimFor = ready.ip; }
    }
    if (scene === 'help') { ui.helpOpen = true; ui.helpAnim = true; }
    if (scene === 'update') { ui.updateOpen = true; ui.lastUpdateStatus = 'available'; }
    if (scene === 'users') {
      ui.openDropdown = 'user';
      send({ cmd: 'set_username', value: 'jetson, root' });
    }
  }

  window.__setMaximized = function (isMax) {
    document.body.classList.toggle('maximized', !!isMax);
  };

  window.__applyProgress = function (scanned, total) {
    const s = S.state;
    if (!s || !s.is_scanning) return;
    s.scan_progress = [scanned, total];
    const pct = total > 0 ? Math.max(0, Math.min(100, Math.round((scanned / total) * 100))) : 0;
    const pillText = document.getElementById('status-pill-text');
    if (pillText) pillText.textContent = `${t('扫描中', 'Scanning')} ${pct}%`;
    const apTitle = document.getElementById('ap-title');
    if (apTitle) apTitle.textContent = pct > 0 ? `${t('正在扫描', 'Scanning')} ${pct}%` : t('正在扫描…', 'Scanning…');
    const apSub = document.getElementById('ap-sub');
    if (apSub && total > 0) apSub.textContent = `${scanned} / ${total} · ${t('端口', 'Ports')} ${s.ports} · ${t('并发', 'Workers')} ${s.concurrency}`;
    const ringLabel = document.getElementById('ap-ring-label');
    if (ringLabel) ringLabel.textContent = `${pct}%`;
    const ringFill = document.getElementById('ap-ring-fill');
    if (ringFill) {
      const circ = 2 * Math.PI * 26;
      ringFill.setAttribute('stroke-dashoffset', (circ * (1 - pct / 100)).toFixed(1));
    }
    const emptyDesc = document.getElementById('empty-scan-desc');
    if (emptyDesc && total > 0) emptyDesc.textContent = `${t('目标', 'Target')} ${s.target} · ${scanned} / ${total} (${pct}%)`;
    const emptyBar = document.getElementById('empty-scan-bar');
    if (emptyBar) emptyBar.style.width = `${pct}%`;
  };

  window.__applyState = function (s) {
    S.state = s;
    if (s.lang) ui.lang = s.lang;
    applyDemo(s);

    if (s.notice && s.notice.seq !== ui.lastNoticeSeq) {
      ui.lastNoticeSeq = s.notice.seq;
      pushToast(s.notice.tone || 'info', s.notice.message);
    }
    const upd = s.update || {};
    const updStatus = upd.status || 'idle';
    const updVersion = upd.latest || '';
    if (updStatus === 'available' && updVersion && updVersion !== ui.lastNotifiedUpdateVersion) {
      ui.lastNotifiedUpdateVersion = updVersion;
      ui.updateOpen = true;
    }
    if (updStatus !== ui.lastUpdateStatus) {
      const prev = ui.lastUpdateStatus;
      ui.lastUpdateStatus = updStatus;
      if (updStatus === 'available' && prev !== 'available' && !updVersion) {
        ui.updateOpen = true;
      } else if (updStatus === 'up_to_date') {
        pushToast('info', `${t('当前已是最新版本', 'Already up to date')} v${upd.current || ''}`);
      } else if (updStatus === 'error' && upd.error) {
        pushToast('error', upd.error);
      }
    }
    if (ui.pendingLauncher && !s.is_connecting) ui.pendingLauncher = null;
    if (s.docker) {
      const ids = (s.docker.containers || []).map(c => c.id);
      if (!ids.includes(ui.dockerSelected)) ui.dockerSelected = s.docker.selected || ids[0] || null;
    } else {
      ui.dockerSelected = null;
    }
    if (ui.drawerIp && !(s.devices || []).some(d => d.ip === ui.drawerIp)) {
      ui.drawerIp = null;
    }
    if (!ui.prefsSynced && !s.demo) {
      ui.prefsSynced = true;
      const savedPorts = loadPref('ls-ports', '');
      const savedConc = loadPref('ls-concurrency', '');
      const savedAutoUpd = loadPref('ls-auto-update', '');
      if (savedPorts && savedPorts !== s.ports) send({ cmd: 'set_ports', value: savedPorts });
      if (savedConc && savedConc !== s.concurrency) send({ cmd: 'set_concurrency', value: savedConc });
      if (savedAutoUpd === '0' || savedAutoUpd === '1') {
        const want = savedAutoUpd === '1';
        if (s.update && s.update.auto_check !== want) {
          send({ cmd: 'set_auto_check_update', value: want });
        }
      }
    }
    render();
  };

  // ---------------------------------------------------------------------------
  // Events
  // ---------------------------------------------------------------------------
  function handleAction(act, el, event) {
    const s = S.state;
    if (!s) return;
    const ds = el.dataset;
    switch (act) {
      case 'page': {
        ui.page = ds.page;
        ui.openDropdown = null;
        if (ds.page !== 'credentials') { ui.editingUser = null; ui.editPassword = ''; }
        render();
        break;
      }
      case 'win-min': send({ cmd: 'window_minimize' }); break;
      case 'win-max': send({ cmd: 'window_toggle_max' }); break;
      case 'win-close': send({ cmd: 'window_close' }); break;
      case 'check-update': {
        if (s.update && s.update.status === 'available') {
          ui.updateOpen = true;
          render();
        } else if (s.update && (s.update.status === 'downloading' || s.update.status === 'checking')) {
          ui.updateOpen = true;
          render();
        } else {
          ui.updateOpen = true;
          ui.lastUpdateStatus = 'checking';
          send({ cmd: 'check_update' });
          render();
        }
        break;
      }
      case 'update-close': {
        ui.updateOpen = false;
        render();
        break;
      }
      case 'update-retry': {
        ui.lastUpdateStatus = 'checking';
        send({ cmd: 'check_update' });
        render();
        break;
      }
      case 'update-toggle-auto': {
        const cur = !(s.update && s.update.auto_check === false);
        const next = !cur;
        savePref('ls-auto-update', next ? '1' : '0');
        send({ cmd: 'set_auto_check_update', value: next });
        break;
      }
      case 'update-install': {
        send({ cmd: 'install_update' });
        break;
      }
      case 'refresh-net': {
        if (!isBusy() && !s.is_refreshing) {
          ui.openDropdown = null;
          send({ cmd: 'refresh_networks' });
          render();
        }
        break;
      }
      case 'theme': {
        ui.theme = ui.theme === 'dark' ? 'light' : 'dark';
        saveTheme(ui.theme);
        render();
        break;
      }
      case 'lang': {
        send({ cmd: 'set_lang', lang: ui.lang === 'zh' ? 'en' : 'zh' });
        break;
      }
      case 'dd': {
        const key = ds.dd;
        ui.openDropdown = ui.openDropdown === key ? null : key;
        render();
        break;
      }
      case 'net': {
        ui.openDropdown = null;
        send({ cmd: 'select_network', id: ds.id });
        render();
        break;
      }
      case 'user': {
        const selected = splitUsernames(s.username);
        const name = ds.username;
        const index = selected.indexOf(name);
        if (index >= 0) selected.splice(index, 1);
        else selected.push(name);
        ui.openDropdown = 'user';
        send({ cmd: 'set_username', value: selected.join(', ') });
        render();
        break;
      }
      case 'user-all': {
        const creds = s.credentials || [];
        const selected = splitUsernames(s.username);
        const allSelected = creds.length > 0 && creds.every(c => selected.includes(c.username));
        const next = allSelected ? [] : creds.map(c => c.username);
        ui.openDropdown = 'user';
        send({ cmd: 'set_username', value: next.join(', ') });
        render();
        break;
      }
      case 'start-scan': send({ cmd: 'start_scan' }); break;
      case 'cancel-scan': send({ cmd: 'cancel_scan' }); break;
      case 'verify': send({ cmd: 'start_verify' }); break;
      case 'filter': ui.filter = ds.f; render(); break;
      case 'clear-search': ui.search = ''; render(); break;
      case 'export': send({ cmd: 'export_results' }); break;
      case 'copy': copyIp(ds.ip); break;
      case 'detail': {
        ui.drawerIp = ds.ip;
        ui.drawerAnimFor = ds.ip;
        ui.noteDraft = null;
        ui.noteDraftIp = null;
        render();
        break;
      }
      case 'close-drawer': {
        ui.drawerIp = null;
        ui.drawerAnimFor = null;
        render();
        break;
      }
      case 'launch': {
        const ip = ds.ip || ui.drawerIp;
        if (ip) {
          ui.pendingLauncher = { ip, tool: ds.tool };
          render();
          send({ cmd: 'launch', ip, tool: ds.tool });
        }
        break;
      }
      case 'open-web': {
        const ip = ds.ip || ui.drawerIp;
        if (ip) {
          const port = parseInt(ds.port, 10);
          let url = `http://${ip}`;
          if (port === 443) url = `https://${ip}`;
          else if (port === 8443) url = `https://${ip}:8443`;
          else if (port && port !== 22 && port !== 80 && port !== 2222 && port !== 3389 && port !== 5900) {
            url = `http://${ip}:${port}`;
          }
          send({ cmd: 'open_url', url });
        }
        break;
      }
      case 'toggle-log': ui.logOpen = !ui.logOpen; savePref('ls-log-open', ui.logOpen ? '1' : '0'); render(); break;
      case 'hist-view': send({ cmd: 'view_history', id: ds.id }); ui.page = 'scan'; render(); break;
      case 'hist-delete': send({ cmd: 'delete_history', id: ds.id }); break;
      case 'exit-history': send({ cmd: 'exit_history' }); break;
      case 'cred-edit': {
        ui.editingUser = ds.username;
        ui.editPassword = '';
        render();
        break;
      }
      case 'cred-cancel': {
        ui.editingUser = null;
        ui.editPassword = '';
        render();
        break;
      }
      case 'cred-del': {
        send({ cmd: 'remove_credential', id: ds.id });
        if (ui.editingUser === ds.username) { ui.editingUser = null; ui.editPassword = ''; }
        break;
      }
      case 'cred-add': {
        const username = ui.credUsername.trim();
        const password = ui.credPassword;
        if (username) {
          send({ cmd: 'add_credential', username, password });
          ui.credUsername = '';
          ui.credPassword = '';
          render();
        }
        break;
      }
      case 'cred-save-edit': {
        const username = ds.username || ui.editingUser;
        if (username && ui.editPassword.trim()) {
          send({ cmd: 'update_credential_password', username, password: ui.editPassword });
          ui.editingUser = null;
          ui.editPassword = '';
          render();
        }
        break;
      }
      case 'toggle-vnc': send({ cmd: 'toggle_vnc' }); break;
      case 'help-open': ui.helpOpen = true; ui.helpAnim = true; render(); break;
      case 'help-close': ui.helpOpen = false; ui.helpAnim = false; render(); break;
      case 'open-url': send({ cmd: 'open_url', url: ds.url }); break;
      case 'docker-select': ui.dockerSelected = ds.id; render(); break;
      case 'docker-close': ui.dockerSelected = null; send({ cmd: 'close_docker' }); break;
      case 'docker-attach': {
        if (ui.dockerSelected) send({ cmd: 'docker_attach', container_id: ui.dockerSelected });
        break;
      }
      case 'backdrop': {
        if (event.target !== el) break;
        const target = ds.target;
        if (target === 'drawer') { ui.drawerIp = null; ui.drawerAnimFor = null; }
        if (target === 'help') { ui.helpOpen = false; ui.helpAnim = false; }
        if (target === 'docker') { ui.dockerSelected = null; send({ cmd: 'close_docker' }); }
        if (target === 'update') ui.updateOpen = false;
        render();
        break;
      }
      default: break;
    }
  }

  // Frameless transparent rounded window: the outer shadow margin + border acts
  // as the native resize grip when not maximized.
  function edgeSize() {
    return document.body.classList.contains('maximized') ? 0 : 16;
  }
  const EDGE_CURSOR = {
    n: 'ns-resize', s: 'ns-resize', e: 'ew-resize', w: 'ew-resize',
    ne: 'nesw-resize', sw: 'nesw-resize', nw: 'nwse-resize', se: 'nwse-resize',
  };
  function edgeAt(x, y) {
    const pad = edgeSize();
    if (pad === 0) return null;
    const w = window.innerWidth;
    const h = window.innerHeight;
    const left = x <= pad;
    const right = x >= w - pad;
    const top = y <= pad;
    const bottom = y >= h - pad;
    if (top && left) return 'nw';
    if (top && right) return 'ne';
    if (bottom && left) return 'sw';
    if (bottom && right) return 'se';
    if (top) return 'n';
    if (bottom) return 's';
    if (left) return 'w';
    if (right) return 'e';
    return null;
  }
  function isHeaderDragTarget(target) {
    if (!target || !target.closest) return false;
    if (!target.closest('.app-header')) return false;
    return !target.closest('button, a, input, textarea, select, .nav, .status-pill, .win-controls');
  }
  document.addEventListener('mousemove', (event) => {
    const edge = edgeAt(event.clientX, event.clientY);
    document.body.style.cursor = edge ? EDGE_CURSOR[edge] : '';
  });
  document.addEventListener('mousedown', (event) => {
    if (event.button !== 0) return;
    const edge = edgeAt(event.clientX, event.clientY);
    if (edge) {
      event.preventDefault();
      send({ cmd: 'window_resize', edge });
      return;
    }
    if (isHeaderDragTarget(event.target)) {
      event.preventDefault();
      send({ cmd: 'window_drag' });
    }
  });
  document.addEventListener('dblclick', (event) => {
    if (isHeaderDragTarget(event.target)) send({ cmd: 'window_toggle_max' });
  });

  document.addEventListener('click', (event) => {
    const target = event.target.closest ? event.target.closest('[data-act]') : null;
    if (target) {
      event.preventDefault();
      handleAction(target.dataset.act, target, event);
      return;
    }
    if (ui.openDropdown && !event.target.closest('.dropdown-anchor')) {
      ui.openDropdown = null;
      render();
    }
  });

  const noteTimers = {};

  document.addEventListener('input', (event) => {
    const el = event.target;
    const field = el && el.dataset ? el.dataset.field : null;
    if (!field) return;
    const value = el.value;
    switch (field) {
      case 'target': send({ cmd: 'set_target', value }); break;
      case 'ports': savePref('ls-ports', value); send({ cmd: 'set_ports', value }); break;
      case 'username': send({ cmd: 'set_username', value }); break;
      case 'password': send({ cmd: 'set_password', value }); break;
      case 'vncpass': send({ cmd: 'set_vnc_password', value }); break;
      case 'search': ui.search = value; render(); break;
      case 'cred-user': ui.credUsername = value; render(); break;
      case 'cred-pass': ui.credPassword = value; render(); break;
      case 'edit-pass': ui.editPassword = value; render(); break;
      case 'note': {
        const ip = el.dataset.ip;
        ui.noteDraft = value;
        ui.noteDraftIp = ip;
        clearTimeout(noteTimers[ip]);
        noteTimers[ip] = setTimeout(() => send({ cmd: 'set_note', ip, note: value }), 350);
        break;
      }
      default: break;
    }
  });

  document.addEventListener('change', (event) => {
    const el = event.target;
    if (el && el.id === 'workers-range') {
      savePref('ls-concurrency', el.value);
      send({ cmd: 'set_concurrency', value: el.value });
    }
  });

  document.addEventListener('input', (event) => {
    const el = event.target;
    if (el && el.id === 'workers-range') {
      const v = parseInt(el.value, 10);
      el.style.setProperty('--pct', `${((v - 16) / (2048 - 16)) * 100}%`);
      const num = document.getElementById('workers-num');
      if (num) num.textContent = String(v);
    }
  });

  document.addEventListener('keydown', (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f') {
      event.preventDefault();
      if (ui.page !== 'scan') { ui.page = 'scan'; render(); }
      const searchEl = document.querySelector('[data-fid="search"]');
      if (searchEl) { searchEl.focus(); searchEl.select(); }
      return;
    }
    if (event.key === 'F5' || ((event.ctrlKey || event.metaKey) && event.key === 'Enter')) {
      event.preventDefault();
      if (S.state && !isBusy() && !S.state.is_refreshing && (S.state.networks || []).length > 0) {
        if (ui.page !== 'scan') { ui.page = 'scan'; render(); }
        send({ cmd: 'start_scan' });
      }
      return;
    }
    if (event.key === 'Escape') {
      if (ui.updateOpen && S.state && S.state.update && (S.state.update.status === 'downloading' || S.state.update.status === 'restarting')) {
        return;
      }
      if (ui.updateOpen) { ui.updateOpen = false; render(); }
      else if (ui.helpOpen) { ui.helpOpen = false; ui.helpAnim = false; render(); }
      else if (S.state && S.state.docker) { ui.dockerSelected = null; send({ cmd: 'close_docker' }); render(); }
      else if (ui.drawerIp) { ui.drawerIp = null; ui.drawerAnimFor = null; render(); }
      else if (ui.openDropdown) { ui.openDropdown = null; render(); }
      else if (S.state && S.state.is_scanning) { send({ cmd: 'cancel_scan' }); }
    }
  });

  // Kick off once the page is ready.
  function boot() {
    document.body.dataset.theme = ui.theme;
    send({ cmd: 'ready' });
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
