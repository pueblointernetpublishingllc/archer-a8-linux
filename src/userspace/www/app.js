/* SPDX-License-Identifier: GPL-2.0-or-later */
'use strict';
// Router admin page. No libraries, no outside requests. All text goes in as text nodes, never as HTML.
const $ = id => document.getElementById(id);
const h = (tag, a, ...kids) => {
  const e = document.createElement(tag);
  for (const k in a || {}) {
    if (k.startsWith('on')) e[k] = a[k];
    else if (a[k] === true) e.setAttribute(k, '');
    else if (a[k] !== false && a[k] != null) e.setAttribute(k, a[k]);
  }
  e.append(...kids.flat(9).filter(x => x != null && x !== false));
  return e;
};
const put = (...kids) => $('main').replaceChildren(...kids.flat(9).filter(Boolean));
let noteT;
const note = t => { $('note').textContent = t; clearTimeout(noteT); noteT = setTimeout(() => $('note').textContent = '', 6000); };
const sleep = ms => new Promise(r => setTimeout(r, ms));

async function api(cmd, data, raw) {
  const r = await fetch('/api/' + cmd, { method: 'POST', headers: { 'X-A8': '1' }, body: raw || JSON.stringify(data || {}) }).catch(() => { throw Error('The router does not answer. Are you still connected to it?') });
  const j = await r.json().catch(() => ({ error: 'The router gave an unreadable answer.' }));
  if (r.status == 401 && cmd != 'login' && cfg) { cfg = null; login(); }
  if (!r.ok) { const e = j.error || 'Something went wrong'; throw Error(e[0].toUpperCase() + e.slice(1) + '.'); }
  return j;
}
let cfg = null, st = {}, hello = {};
const load = async () => { cfg = await api('config') };
const save = async (ch, msg) => { await api('set', ch); await load(); note(msg || 'Saved') };

// --- forms ------------------------------------------------------------------------------------
let uid = 0;
// field: [key, label, type, extra]; type: text pass num check area or an array of [value, label]
function field(key, label, type, o = {}) {
  const id = 'f' + ++uid, v = o.value ?? cfg?.[key] ?? '';
  const help = o.help && h('p', { class: 'help', id: id + 'h' }, o.help);
  const a = { id, name: key, 'aria-describedby': o.help && id + 'h', required: o.req, autocomplete: o.auto || 'off' };
  let i;
  if (type == 'check') { i = h('input', { ...a, type: 'checkbox' }); i.checked = v == '1'; return h('div', {}, h('div', { class: 'check' }, i, h('label', { for: id }, label)), help); }
  if (Array.isArray(type)) { i = h('select', a, type.map(([v, t]) => h('option', { value: v }, t))); i.value = v; }
  else if (type == 'area') { i = h('textarea', { ...a, spellcheck: 'false' }); i.value = v; }
  else { i = h('input', { ...a, type: type == 'pass' ? 'password' : 'text', inputmode: type == 'num' ? 'numeric' : null, placeholder: o.hint, maxlength: o.max, autocapitalize: 'none', spellcheck: 'false' }); i.value = v; }
  const show = type == 'pass' && h('div', { class: 'check' }, h('input', { type: 'checkbox', id: id + 's', onchange: e => i.type = e.target.checked ? 'text' : 'password' }), h('label', { for: id + 's' }, 'Show'));
  return h('div', {}, h('label', { for: id }, label), i, help, show);
}
const values = f => Object.fromEntries([...f.elements].filter(e => e.name).map(e => [e.name, e.type == 'checkbox' ? (e.checked ? '1' : '0') : e.value.trim()]));
// a card with fields; go(values) does the work and may throw
function form(title, fields, go, btn = 'Save', more) {
  const bad = h('div', { role: 'alert' }), b = h('button', {}, btn);
  const f = h('form', { class: 'card', novalidate: true, onsubmit: async e => {
    e.preventDefault(); b.disabled = true; bad.replaceChildren();
    try { await go(values(f), f); } catch (x) { bad.replaceChildren(h('p', { class: 'msg bad' }, x.message)); }
    b.disabled = false;
  } }, title && h('h2', {}, title), fields, bad, h('div', { class: 'row' }, b, more));
  return f;
}
const changed = v => Object.fromEntries(Object.entries(v).filter(([k, x]) => x != (cfg[k] ?? '')));
const settings = (title, fields, msg) => form(title, fields, v => save(changed(v), msg));
const list = k => Object.keys(cfg).filter(x => x.startsWith(k + '.') && /^\d+$/.test(x.slice(k.length + 1))).map(x => [x, cfg[x]]).sort((a, b) => a[0].slice(k.length + 1) - b[0].slice(k.length + 1));
const free = k => { for (let i = 0; ; i++) if (!((k + '.' + i) in (cfg || {}))) return k + '.' + i };
const ask = q => confirm(q);
const dl = o => h('dl', {}, Object.entries(o).filter(x => x[1] !== '' && x[1] != null).map(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));
const card = (t, ...k) => h('section', { class: 'card' }, t && h('h2', {}, t), k);
const size = n => { for (const u of ['B', 'KB', 'MB', 'GB', 'TB']) { if (n < 1000 || u == 'TB') return (n < 10 && u != 'B' ? n.toFixed(1) : Math.round(n)) + ' ' + u; n /= 1000 } };
const ago = s => s < 90 ? s + ' s' : s < 5400 ? Math.round(s / 60) + ' min' : s < 172800 ? Math.round(s / 3600) + ' h' : Math.round(s / 86400) + ' days';

// parts of the internet settings, for the first start and the Internet page
const parts = () => ({
  pppoe: h('div', {}, field('wan.user', 'User name from your provider', 'text', { max: 128 }), field('wan.pass', 'Password from your provider', 'pass', { max: 128 })),
  static: h('div', {}, field('wan.ip', 'Address with prefix', 'text', { hint: '203.0.113.10/24' }), field('wan.gw', 'Gateway', 'text'), field('wan.dns1', 'DNS server', 'text'), field('wan.dns2', 'Second DNS server', 'text')),
  wifi: h('div', {}, field('uplink.ssid', 'Name of that network', 'text', { max: 32, help: 'Exactly as it is shown on a phone, with capital letters.' }), field('uplink.key', 'Its password', 'pass', { max: 63 }), field('uplink.band', 'Band', [['5', '5 GHz (faster)'], ['2', '2.4 GHz (longer range)']], { value: cfg?.['uplink.band'] || '5', help: 'This band then has no network of your own; the other one keeps it.' })),
});
// shows the part that belongs to the choice
const pick = (box, g) => { const s = box.querySelector('select'), f = () => { for (const k in g) g[k].hidden = s.value != k }; s.addEventListener('change', f); f(); return [box, Object.values(g)] };
const wg = (text, k) => (text.match(new RegExp('^\\s*' + (k == 'SSHKey' ? '#?\\s*' : '') + k + '\\s*=\\s*(.+?)\\s*$', 'im')) || [])[1] || '';
// the way in from far away: text made on the owner's server, and its address if it is another one now
const TUN = 'The text that your own server made for this router. It starts with [Interface].';
function tunnel(text, host) {
  const c = {};
  if (text) {
    for (const k of ['PrivateKey', 'Address', 'PublicKey', 'AllowedIPs']) if (!wg(text, k)) throw Error('The connection text is not complete: ' + k + ' is missing');
    const ip = k => wg(text, k).split(',')[0].trim().replace(/\/32$/, ''), key = wg(text, 'SSHKey').split(/\s+/).slice(0, 2).join(' ');
    Object.assign(c, { 'mgmt.key': wg(text, 'PrivateKey'), 'mgmt.ip': ip('Address'), 'mgmt.hub': ip('AllowedIPs'), 'mgmt.peer': wg(text, 'PublicKey'), 'mgmt.psk': wg(text, 'PresharedKey'), 'mgmt.host': wg(text, 'Endpoint'), 'ssh.on': '1' });
    if (key && !(cfg && list('ssh.key').some(x => x[1].startsWith(key)))) c[free('ssh.key')] = key;
  }
  if (host && host != (cfg?.['mgmt.host'] || '')) c['mgmt.host'] = host;
  return c;
}

// --- pages ------------------------------------------------------------------------------------
let last, timer;
const pages = {
  home: ['Home', async () => {
    const box = h('div', {});
    put(h('h1', {}, 'Home'), box);
    const draw = async () => {
      st = await api('status');
      const w = st.wan, t = Date.now(), r = last && t > last.t ? [w.rx - last.rx, w.tx - last.tx].map(d => Math.max(0, d) * 8000 / (t - last.t)) : null;
      last = { t, rx: w.rx, tx: w.tx };
      const on = w.cable && (w.ip || w.ip6), u = w.wifi;
      box.replaceChildren(...[
        !st.firewall && h('p', { class: 'msg bad', role: 'alert' }, 'The firewall could not be loaded, so internet sharing is off. See the log on the System page.'),
        !st.saved && h('p', { class: 'msg bad' }, 'Settings cannot be saved on this router right now. They will be lost at the next restart.'),
        w.clash && h('div', { class: 'msg' }, h('p', {}, (u ? 'The Wi-Fi network that brings the internet' : 'Your modem') + ' uses the same address range as your home network, so the connection cannot work yet.'), h('button', { onclick: moveLan }, 'Move the home network to 192.168.10.1')),
        card('Internet', h('p', { class: 'big ' + (on && st.online ? 'good' : 'err') }, on ? st.online ? 'Connected' : 'Connected, but nothing on the internet answers yet' : u ? (u.on ? 'Joined the Wi-Fi network, waiting for an address' : 'Not connected: ' + u.why) : w.cable ? 'Not connected' : 'No cable in the internet port'),
          dl({ 'Comes from': u ? 'Wi-Fi network ' + u.ssid + (u.on ? ', channel ' + u.chan + (u.signal ? ', ' + u.signal + ' dBm' : '') : '') : '', Address: w.ip, 'IPv6 address': w.ip6, 'IPv6 network': w.net6, 'Connected for': on && w.up ? ago(w.up) : '', Now: r && on ? 'down ' + size(r[0] / 8) + '/s, up ' + size(r[1] / 8) + '/s' : '', 'Since restart': 'down ' + size(w.rx) + ', up ' + size(w.tx) })),
        st.dns && card('Name lookup', dl({ Encrypted: st.dns.tls ? 'yes, connected' : cfg['dns.mode'] == 'isp' ? 'no, your provider answers' : 'yes, connects when needed', Lookups: st.dns.total, Blocked: cfg['dns.block'] == '1' ? st.dns.blocked + ' (' + st.dns.names.toLocaleString() + ' names on the list)' : '' })),
        card('Wi-Fi', wifiState(), dl(Object.fromEntries(st.radios.map(x => [x.five ? '5 GHz' : '2.4 GHz', u && u.band == (x.five ? '5' : '2') ? 'brings the internet, no network of its own' : x.on ? 'on, ' + (x.five && cfg['wifi.ssid5'] || cfg['wifi.ssid']) : cfg[x.five ? 'wifi.on5' : 'wifi.on2'] == '1' ? 'not running' + (x.why ? ': ' + x.why : '') : 'switched off'])))),
        card('Router', dl({ 'Running for': ago(st.uptime), 'Free memory': Math.round(st.free / 1024) + ' of ' + Math.round(st.mem / 1024) + ' MB', Connections: st.conns, Clock: st.synced ? new Date(st.time * 1000).toLocaleString() : 'waiting for the internet', Firmware: st.version })),
      ].filter(Boolean));
    };
    await draw(); timer = setInterval(() => draw().catch(() => {}), 5000);
  }],
  net: ['Internet', () => {
    const p = field('wan.proto', 'Connection type', [['dhcp', 'Automatic (most providers)'], ['pppoe', 'PPPoE (user name and password)'], ['static', 'Fixed address']]);
    const { wifi, ...g } = parts();
    const w = field('uplink.on', 'The internet comes from', [['0', 'The internet port (cable)'], ['1', 'Another Wi-Fi network']]);
    put(h('h1', {}, 'Internet'), settings('Source', pick(w, { 1: wifi }), 'Saved. The connection is being set up.'),
      settings('Connection', [pick(p, g), field('wan.ip6', 'Use IPv6 if the provider offers it', 'check'),
        h('details', {}, h('summary', {}, 'Advanced'), field('wan.vlan', 'VLAN number', 'num', { help: 'Only if your provider asks for it. 0 = none.' }), field('wan.mtu', 'Packet size (MTU)', 'num'), field('wan.mac', 'Hardware (MAC) address', 'text', { help: 'Leave empty for the router’s own.' }))]),
      form('Home network', [field('lan.ip', 'Router address', 'text', { help: 'With prefix length. After a change, open the page at the new address.' }), field('dhcp.on', 'Give addresses to devices automatically', 'check'), field('dhcp.first', 'First automatic address', 'num', { help: 'Last number, for example 100.' }), field('dhcp.count', 'How many', 'num')],
        async v => { const c = changed(v), m = c['lan.ip']; await save(c); if (m) moved(m) }),
      settings('Smooth connection', [h('p', { class: 'help' }, 'Keeps video calls and games responsive while something else downloads. Enter about 90 % of your measured speed. Best up to roughly 100–200 Mbit/s on this router (not yet measured on hardware).'), field('sqm.on', 'On', 'check'), field('sqm.down', 'Download in kbit/s', 'num'), field('sqm.up', 'Upload in kbit/s', 'num')]));
  }],
  wifi: ['Wi-Fi', async () => {
    st = await api('status');
    const sec = [['mixed', 'WPA2 and WPA3 (recommended)'], ['wpa3', 'WPA3 only (newer devices)'], ['wpa2', 'WPA2 only (very old devices)']];
    put(h('h1', {}, 'Wi-Fi'), wifiState(),
      settings('Your Wi-Fi', [field('wifi.ssid', 'Name', 'text', { max: 32 }), field('wifi.key', 'Password', 'pass', { max: 63, help: 'At least 8 characters; longer is safer.' }), field('wifi.sec', 'Security', sec), field('wifi.on2', '2.4 GHz on (longer range)', 'check'), field('wifi.on5', '5 GHz on (faster)', 'check'),
        h('details', {}, h('summary', {}, 'Advanced'), field('wifi.ssid5', 'Separate name for 5 GHz', 'text', { max: 32, help: 'Empty = same name.' }), field('wifi.chan2', '2.4 GHz channel', [['0', 'Automatic (finds a free one)'], ...[...Array(11)].map((_, i) => ['' + (i + 1), 'Channel ' + (i + 1)])], { help: 'Automatic listens for about 8 seconds when the router starts and when you save it here, then keeps that channel. Channels 1 to 3 can be slow on this router.' }), field('wifi.width2', '2.4 GHz width', [['20', '20 MHz'], ['40', '40 MHz']]),
          field('wifi.chan5', '5 GHz channel', [['0', 'Automatic (finds a free one)'], ...['36', '40', '44', '48', '149', '153', '157', '161', '165'].map(c => [c, 'Channel ' + c])], { help: 'Radar channels are not offered, this radio may not use them.' }), field('wifi.width5', '5 GHz width', [['80', '80 MHz'], ['40', '40 MHz'], ['20', '20 MHz']]), field('wifi.hide', 'Hide the network name', 'check'), field('wifi.radio', 'Radio on (off = the driver is not started)', 'check'))], 'Saved. Wi-Fi restarts; you may need to reconnect.'),
      settings('Guest network', [h('p', { class: 'help' }, 'Internet only. Guests cannot see your devices, each other or this page.'), field('guest.on', 'On', 'check'), field('guest.ssid', 'Name', 'text', { max: 32 }), field('guest.key', 'Password', 'pass', { max: 63 })]));
  }],
  dev: ['Devices', async () => {
    const d = await api('devices');
    const find = (k, m) => list(k).find(x => x[1].split('|')[0].toLowerCase() == m);
    d.sort((a, b) => b.on - a.on || (a.name || a.ip).localeCompare(b.name || b.ip));
    put(h('h1', {}, 'Devices'), card(null, d.length ? d.map(x => {
      const n = find('dev', x.mac), f = find('host', x.mac), nm = n ? n[1].split('|')[1] : x.name || 'Unnamed device', off = n && n[1].split('|')[2] == '1';
      return h('details', { class: 'item' }, h('summary', {}, h('b', {}, nm), h('span', {}, x.ip || x.ip6), h('span', {}, [x.guest && 'guest', x.on ? 'online' : 'not seen lately', x.signal && x.signal + ' dBm', off && 'internet off'].filter(Boolean).join(', '))),
        dl({ 'Hardware address': x.mac, IPv6: x.ip6 }),
        inner([field('n', 'Name', 'text', { value: nm, max: 32 }), field('b', 'Block internet for this device', 'check', { value: off ? '1' : '0' }), x.ip && field('f', 'Always give it the address ' + x.ip, 'check', { value: f ? '1' : '0' })], async v => {
          const c = { [n ? n[0] : free('dev')]: [x.mac, v.n, v.b].join('|') };
          if ('f' in v) { const s = f ? f[0] : free('host'); if (v.f == '1') c[s] = [x.mac, x.ip, (v.n.replace(/[^a-zA-Z0-9-]+/g, '-').replace(/^-+|-+$/g, '') || 'device').slice(0, 63)].join('|'); else if (f) c[s] = ''; }
          await save(c); show();
        }));
    }) : h('p', {}, 'No devices yet.')));
  }],
  dns: ['Filter', () => {
    const cu = (cfg['dns.custom'] || '||').split('|'), m = field('dns.mode', 'Who answers name lookups', [['quad9', 'Quad9, encrypted, blocks known malware sites'], ['cloudflare', 'Cloudflare, encrypted'], ['google', 'Google, encrypted'], ['custom', 'Another server'], ['isp', 'Your internet provider, not encrypted']]);
    const c = h('div', {}, field('cip', 'Server address', 'text', { value: cu[0] }), field('cn', 'Server name for encryption', 'text', { value: cu[1], help: 'Example: dns.example.net. Leave empty for a plain server.' }), field('cp', 'Key pin (optional)', 'text', { value: cu[2] }));
    const s = m.querySelector('select'), u = () => c.hidden = s.value != 'custom'; s.onchange = u; u();
    const urls = list('dns.list').map(x => x[1]).join('\n');
    const lines = (k, max) => (v) => { const w = v.split(/\s+/).filter(Boolean), o = {}; if (w.length > max) throw Error('At most ' + max + ' entries'); for (const x of list(k)) o[x[0]] = ''; w.forEach((x, i) => o[k + '.' + i] = x); return o };
    const txt = k => list(k).map(x => x[1]).join('\n');
    put(h('h1', {}, 'Name lookup and filter'),
      form('Name lookup (DNS)', [m, c, field('dns.force', 'Make all devices use this router for lookups', 'check')], v => save({ ...(v['dns.mode'] == 'custom' ? { 'dns.custom': [v.cip, v.cn, v.cp].join('|') } : {}), 'dns.mode': v['dns.mode'], 'dns.force': v['dns.force'] })),
      form('Ad and tracker filter', [field('dns.block', 'On', 'check'), field('l', 'List addresses', 'area', { value: urls, help: 'https:// addresses of lists, one per line, up to 4. They are downloaded once a day.' }), h('button', { type: 'button', class: 'plain', onclick: e => { e.target.form.elements.l.value = 'https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/light-onlydomains.txt' } }, 'Suggest a list'),
        field('d', 'Also block', 'area', { value: txt('dns.deny'), help: 'One name per line, including everything below it.' }), field('a', 'Never block', 'area', { value: txt('dns.allow') })],
        v => save({ 'dns.block': v['dns.block'], ...lines('dns.list', 4)(v.l), ...lines('dns.deny', 64)(v.d), ...lines('dns.allow', 64)(v.a) })));
  }],
  vpn: ['WireGuard', async () => {
    st = await api('status');
    const seen = k => { const s = (st.wg || []).find(x => x.key == k); return s && s.ago ? 'active ' + ago(s.ago) + ' ago, ' + size(s.rx) + ' in, ' + size(s.tx) + ' out' : 'not connected yet' };
    const peers = list('wg.peer'), v = (st.vpn || [])[0], out = h('div', {});
    put(h('h1', {}, 'WireGuard'),
      settings('Reach home from outside', [field('wg.on', 'On', 'check'), field('wg.port', 'Port', 'num'), field('wg.host', 'Your internet name', 'text', { help: 'If you have one (dynamic DNS). Empty = the current internet address.' }), field('wg.ip', 'Private network for connected devices', 'text')]),
      cfg['wg.on'] == '1' && [card('Allowed devices', peers.length ? peers.map(([k, r]) => { const p = r.split('|'); return h('div', { class: 'item' }, h('b', {}, p[1]), h('p', { class: 'help' }, seen(p[2])), h('button', { class: 'danger', onclick: async () => { if (ask('Remove ' + p[1] + '? It can no longer connect.')) { await save({ [k]: '' }); show() } } }, 'Remove', h('span', { class: 'skip' }, ' ' + p[1]))) }) : h('p', {}, 'None yet.')),
        form('Add a phone or computer', [field('name', 'Name', 'text', { value: '', max: 32 }), field('split', 'Only for reaching home (other traffic stays direct)', 'check', { value: '0' })], async x => {
          const r = await api('wgpeer', x); await load();
          out.replaceChildren(card('Ready for ' + x.name, h('p', {}, 'Scan this with the WireGuard app. It contains the private key and is shown only once.'), qr(r.conf), h('details', {}, h('summary', {}, 'Show as text'), h('pre', {}, r.conf)), h('button', { onclick: () => file(x.name.replace(/\W+/g, '-') + '.conf', r.conf) }, 'Save as file'), h('button', { class: 'plain', onclick: show }, 'Done')));
          out.scrollIntoView();
        }, 'Add'), out],
      form('Send home traffic through a VPN provider', [v && h('p', { class: v.ago && v.ago < 200 ? 'good' : 'err' }, v.ago && v.ago < 200 ? 'Connected to ' + v.from : 'No answer from the VPN server yet'), field('vpn.on', 'On', 'check'), field('vpn.all', 'All traffic, and stop it if the VPN is down', 'check', { help: 'Also guests, devices that connect to this router with WireGuard, and name lookups. Port forwards from the internet do not work meanwhile.' }), field('c', cfg['vpn.peer'] ? 'Replace the configuration' : 'Configuration from your provider', 'area', { value: '', help: 'Paste the whole WireGuard .conf file.' })], async v => {
        const c = { 'vpn.on': v['vpn.on'], 'vpn.all': v['vpn.all'] };
        if (v.c) { const g = k => wg(v.c, k); Object.assign(c, { 'vpn.key': g('PrivateKey'), 'vpn.ip': g('Address').split(',').map(a => a.trim()).map(a => a.includes('/') ? a : a + (a.includes(':') ? '/128' : '/32')).join(','), 'vpn.peer': g('PublicKey'), 'vpn.psk': g('PresharedKey'), 'vpn.host': g('Endpoint'), 'vpn.nets': g('AllowedIPs'), 'vpn.dns': g('DNS').split(',').map(a => a.trim()).filter(a => /^[\d.]+$|:/.test(a)).map(a => a + (a.includes(':') ? '/128' : '/32')).join(',') }) }
        await save(c); show();
      }));
  }],
  fw: ['Firewall', () => {
    const pr = [['tcp', 'TCP'], ['udp', 'UDP'], ['both', 'TCP and UDP']];
    const rules = (k, title, help, f, head, mk) => card(title, h('p', { class: 'help' }, help), [...list(k), [free(k), '']].map(([key, r]) => { const p = r.split('|'); return h('details', { class: 'item' }, h('summary', {}, r ? [h('b', {}, p[1]), h('span', {}, head(p) + (p[0] == '1' ? '' : ' (off)'))] : h('b', {}, 'Add')),
      inner(f(p, r), async v => { await save({ [key]: mk(v) }); show() }, r && h('button', { type: 'button', class: 'danger', onclick: async () => { await save({ [key]: '' }); show() } }, 'Delete'))) }));
    put(h('h1', {}, 'Firewall'), h('p', {}, 'Everything coming in from the internet is refused unless you open it here.'),
      rules('fwd', 'Port forwards', 'Lets the internet reach one device at home.', (p, r) => [field('on', 'On', 'check', { value: r ? p[0] : '1' }), field('n', 'Name', 'text', { value: p[1], max: 32 }), field('p', 'Protocol', pr, { value: p[2] || 'tcp' }), field('o', 'Port from outside', 'text', { value: p[3], help: 'One port, or a range like 5000-5010.' }), field('i', 'Device address', 'text', { value: p[4], hint: cfg['lan.ip'].replace(/\d+\/.*/, '20') }), field('t', 'Port on the device', 'num', { value: p[5] && p[5] != '0' ? p[5] : '', help: 'Empty = same port.' })], p => p[2] + ' ' + p[3] + ' to ' + p[4], v => [v.on, v.n, v.p, v.o, v.i, v.t || '0'].join('|')),
      rules('hole', 'IPv6 openings', 'IPv6 devices have their own address; this opens a port to one of them.', (p, r) => [field('on', 'On', 'check', { value: r ? p[0] : '1' }), field('n', 'Name', 'text', { value: p[1], max: 32 }), field('p', 'Protocol', pr, { value: p[2] || 'tcp' }), field('o', 'Port', 'text', { value: p[3] }), field('i', 'Device IPv6 address', 'text', { value: p[4] })], p => p[2] + ' ' + p[3] + ' to ' + p[4], v => [v.on, v.n, v.p, v.o, v.i].join('|')),
      settings('Other', [field('fw.ping', 'Answer pings from the internet', 'check')]));
  }],
  sys: ['System', async () => {
    const lg = await api('log'), up = h('div', {}); st = await api('status'); hello.user ||= (await api('hello')).user;
    const m = (st.mgmt || [])[0], live = m && m.ago && m.ago < 200;
    put(h('h1', {}, 'System'), settings('Name', [field('sys.name', 'Router name', 'text', { max: 63, help: 'Also reachable as name.lan' })]),
      form('Change the login', [field('user', 'User name', 'text', { value: hello.user, max: 32, auto: 'username' }), field('old', 'Current password', 'pass', { value: '', auto: 'current-password' }), field('password', 'New password', 'pass', { value: '', auto: 'new-password', help: 'At least 10 characters.' })], async (v, f) => { await api('passwd', v); hello.user = v.user || hello.user; f.reset(); f.elements.user.value = hello.user; note('Login changed') }, 'Change'),
      form('Firmware update', [h('p', {}, 'Installed: ' + hello.version), h('label', { for: 'fw' }, 'Firmware file'), h('input', { type: 'file', id: 'fw' }), up], async (v, f) => {
        const x = f.querySelector('#fw').files[0]; if (!x) throw Error('Choose a file first'); if (x.size > 4e6) throw Error('This file is too large for the router');
        up.replaceChildren(h('p', {}, 'Uploading and checking…')); let i;
        try { i = await api('upload', 0, x) } finally { up.replaceChildren() }
        up.replaceChildren(form('Version ' + i.version, [h('p', { class: i.signed ? 'good' : 'msg' }, i.signed ? 'Signed with your update key, checksum correct.' : 'Checksum correct, but not signed with your update key. Go on only if you built it yourself or want to return to the manufacturer’s firmware.'), !i.signed && field('unsigned', 'I trust this file', 'check', { value: '0' }), field('password', 'Admin password', 'pass', { value: '', auto: 'current-password' })],
          async v => { await api('flash', v); wait('Installing. This takes about two minutes. Do not switch the router off.') }, 'Install now'));
      }, 'Upload and check'),
      form('Backup', [h('p', { class: 'help' }, 'The file contains every setting and is encrypted with this password.'), field('password', 'Backup password', 'pass', { value: '', auto: 'new-password' })], async v => file('router-backup.txt', (await api('backup', v)).data), 'Save backup'),
      form('Restore', [h('label', { for: 'bk' }, 'Backup file'), h('input', { type: 'file', id: 'bk' }), field('password', 'Backup password', 'pass', { value: '' })], async (v, f) => { const x = f.querySelector('#bk').files[0]; if (!x) throw Error('Choose a file first'); if (x.size > 6e4) throw Error('That is not a backup file'); await api('restore', { ...v, data: await x.text() }); wait('Settings restored.') }, 'Restore'),
      form('SSH', [h('p', { class: 'help' }, 'For experts. Only from the home network and through the management tunnel, keys only, user root.'), field('ssh.on', 'On', 'check'), field('k', 'Public keys', 'area', { value: list('ssh.key').map(x => x[1]).join('\n'), help: 'One per line, up to 4.' })], v => { const o = { 'ssh.on': v['ssh.on'] }; for (const x of list('ssh.key')) o[x[0]] = ''; v.k.split('\n').map(x => x.trim()).filter(Boolean).forEach((x, i) => o['ssh.key.' + i] = x); return save(o) }),
      form('Management from far away', [h('p', { class: 'help' }, 'The router calls a server of yours. From there you can log in over SSH and install new firmware, wherever the router is. No home traffic goes that way, and the server cannot reach your devices.'), m && h('p', { class: live ? 'good' : 'err' }, live ? 'Connected' : 'No answer from the server yet'),
        field('mgmt.on', 'On', 'check'), field('mgmt.host', 'Server address and port', 'text', { hint: '203.0.113.5:51821', help: 'Numbers, not a name, so that it also works when name lookups do not.' }), field('t', cfg['mgmt.peer'] ? 'Replace the connection text' : 'Connection text', 'area', { value: '', help: TUN })],
        async v => { await save({ ...tunnel(v.t, v['mgmt.host']), 'mgmt.on': v['mgmt.on'] }); show() }),
      form('Start over', [h('p', { class: 'help' }, 'Erases every setting.'), field('password', 'Admin password', 'pass', { value: '', auto: 'current-password' })], async v => { if (ask('Erase all settings?')) { await api('factory', v); wait('Erasing settings.') } }, 'Factory reset', h('button', { type: 'button', class: 'plain', onclick: async () => { if (ask('Restart the router?')) { await api('reboot'); wait('Restarting.') } } }, 'Restart only')),
      form('Diagnosis', [h('p', { class: 'help' }, 'Signal, link rates, processor load and the logs as one text file. It contains names of networks and hardware addresses, but no passwords.')], async () => file('router-diagnosis.txt', (await api('diag')).text), 'Save as file'),
      card('Log', h('pre', { class: 'log', tabindex: '0', 'aria-label': 'Log' }, lg.map(l => { const [t, ...r] = l.split(' '); return (t > 0 ? new Date(t * 1000).toLocaleTimeString() : 'start+' + (-t - 1) + 's') + '  ' + r.join(' ') }).reverse().join('\n'))));
  }],
};
// why there is no Wi-Fi, if there is none
const wifiState = () => st.wifi && h('div', { class: 'msg' }, st.wifi == 'starting' ? 'Wi-Fi is starting.' : 'Wi-Fi is not available: ' + st.wifi + '. The wired ports keep working.', st.wifi.startsWith('kept off') && h('div', { class: 'row' }, h('button', { onclick: async () => { await api('radio'); note('Starting the radio'); show(); } }, 'Try again')));
// form without its own card, for use inside lists
function inner(f, go, more) { const x = form(null, f, go, 'Save', more); x.className = ''; return x }
function file(name, text) { const u = URL.createObjectURL(new Blob([text])); h('a', { href: u, download: name }).click(); setTimeout(() => URL.revokeObjectURL(u), 5000) }
async function moveLan() { await api('set', { 'lan.ip': '192.168.10.1/24' }); moved('192.168.10.1/24') }
function moved(a) { const u = 'http://' + a.split('/')[0] + '/'; clearInterval(timer); put(card('The router has a new address', h('p', {}, 'Reconnect your device (unplug the cable or switch Wi-Fi off and on), then open:'), h('p', { class: 'big' }, h('a', { href: u }, u)))) }
async function wait(t, more, ms = 8000) {
  clearInterval(timer); cfg = null; $('nav').hidden = true;
  put(card(null, h('p', { class: 'big' }, t), more && h('p', {}, more), h('p', { role: 'status' }, 'This page continues by itself.'), h('progress', { 'aria-label': 'Waiting for the router' })));
  await sleep(ms);
  for (; ;) { try { await api('hello'); return start() } catch { await sleep(3000) } }
}

// --- QR code (byte mode, error level L, versions 1-20) -------------------------------------------
function qr(text) {
  const b = [...new TextEncoder().encode(text)], EC = [7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28], BL = [1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8];
  const raw = v => { let r = (16 * v + 128) * v + 64; if (v > 1) { const a = Math.floor(v / 7) + 2; r -= (25 * a - 10) * a - 55; if (v > 6) r -= 36 } return r >> 3 };
  let v = 1; while (v <= 20 && raw(v) - EC[v - 1] * BL[v - 1] < b.length + (v > 9 ? 3 : 2)) v++;
  if (v > 20) return h('p', {}, 'Too long for a QR code; use the text.');
  const n = 17 + 4 * v, ec = EC[v - 1], bl = BL[v - 1], cap = raw(v) - ec * bl, bits = [];
  const push = (x, k) => { while (k--) bits.push(x >> k & 1) };
  push(4, 4); push(b.length, v > 9 ? 16 : 8); b.forEach(x => push(x, 8)); push(0, Math.min(4, cap * 8 - bits.length)); while (bits.length % 8) bits.push(0);
  const d = []; for (let i = 0; i < bits.length; i += 8) d.push(parseInt(bits.slice(i, i + 8).join(''), 2)); for (let p = 236; d.length < cap; p ^= 253) d.push(p);
  // Reed-Solomon over GF(256)
  const mul = (x, y) => { let z = 0; for (let i = 7; i >= 0; i--) { z = z << 1 ^ (z >> 7) * 285; z ^= (y >> i & 1) * x } return z };
  let g = Array(ec).fill(0), r = 1; g[ec - 1] = 1; for (let i = 0; i < ec; i++) { for (let j = 0; j < ec; j++) g[j] = mul(g[j], r) ^ (g[j + 1] || 0); r = mul(r, 2) }
  const short = bl - raw(v) % bl, len = Math.floor(raw(v) / bl) - ec, D = [], E = [];
  for (let i = 0, k = 0; i < bl; i++) { const c = d.slice(k, k += len + (i >= short)), e = Array(ec).fill(0); for (const x of c) { const f = x ^ e.shift(); e.push(0); g.forEach((y, j) => e[j] ^= mul(y, f)) } D.push(c); E.push(e) }
  const all = []; for (let i = 0; i <= len; i++) for (const c of D) if (i < c.length) all.push(c[i]); for (let i = 0; i < ec; i++) for (const e of E) all.push(e[i]);
  const m = [...Array(n)].map(() => Array(n).fill(0)), fix = m.map(x => x.slice());
  const set = (x, y, c) => { if (x >= 0 && y >= 0 && x < n && y < n) { m[y][x] = +c; fix[y][x] = 1 } };
  for (let i = 0; i < n; i++) { set(6, i, i % 2 == 0); set(i, 6, i % 2 == 0) }
  for (const [x, y] of [[3, 3], [n - 4, 3], [3, n - 4]]) for (let i = -4; i < 5; i++) for (let j = -4; j < 5; j++) { const q = Math.max(Math.abs(i), Math.abs(j)); set(x + i, y + j, q != 2 && q != 4) }
  if (v > 1) { const a = Math.floor(v / 7) + 2, s = Math.ceil((v * 4 + 4) / (a * 2 - 2)) * 2, P = [6]; for (let p = n - 7; P.length < a; p -= s) P.splice(1, 0, p); P.forEach((x, i) => P.forEach((y, j) => { if (!(i == 0 && j == 0 || i == 0 && j == a - 1 || i == a - 1 && j == 0)) for (let k = -2; k < 3; k++) for (let l = -2; l < 3; l++) set(x + k, y + l, Math.max(Math.abs(k), Math.abs(l)) != 1) })) }
  const fmt = k => { let x = 8 | k, y = x; for (let i = 0; i < 10; i++) y = y << 1 ^ (y >> 9) * 1335; x = (x << 10 | y) ^ 21522; const t = i => x >> i & 1; for (let i = 0; i < 6; i++) set(8, i, t(i)); set(8, 7, t(6)); set(8, 8, t(7)); set(7, 8, t(8)); for (let i = 9; i < 15; i++) set(14 - i, 8, t(i)); for (let i = 0; i < 8; i++) set(n - 1 - i, 8, t(i)); for (let i = 8; i < 15; i++) set(8, n - 15 + i, t(i)); set(8, n - 8, 1) };
  fmt(0);
  if (v > 6) { let y = v; for (let i = 0; i < 12; i++) y = y << 1 ^ (y >> 11) * 7973; y |= v << 12; for (let i = 0; i < 18; i++) { const a = n - 11 + i % 3, c = Math.floor(i / 3); set(a, c, y >> i & 1); set(c, a, y >> i & 1) } }
  let k = 0; for (let x = n - 1; x > 0; x -= 2) { if (x == 6) x = 5; for (let i = 0; i < n; i++) for (let j = 0; j < 2; j++) { const X = x - j, Y = (x + 1 & 2) == 0 ? n - 1 - i : i; if (!fix[Y][X] && k < all.length * 8) { m[Y][X] = all[k >> 3] >> (7 - (k & 7)) & 1; k++ } } }
  // choose the mask with the fewest long runs and blocks (a shortened form of the standard's scoring)
  const F = [(x, y) => (x + y) % 2, (x, y) => y % 2, x => x % 3, (x, y) => (x + y) % 3, (x, y) => (Math.floor(x / 3) + Math.floor(y / 2)) % 2, (x, y) => x * y % 2 + x * y % 3, (x, y) => (x * y % 2 + x * y % 3) % 2, (x, y) => ((x + y) % 2 + x * y % 3) % 2];
  let best, low = 1 / 0;
  F.forEach((f, q) => { const t = m.map((r, y) => r.map((c, x) => fix[y][x] ? c : c ^ (f(x, y) == 0))); let s = 0; for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) { if (x > 3 && [1, 2, 3, 4].every(i => t[y][x - i] == t[y][x])) s++; if (y > 3 && [1, 2, 3, 4].every(i => t[y - i][x] == t[y][x])) s++; if (x && y && t[y][x] == t[y - 1][x] && t[y][x] == t[y][x - 1] && t[y][x] == t[y - 1][x - 1]) s += 3 } if (s < low) { low = s; best = [q, t] } });
  best[1].forEach((r, y) => m[y] = r); fmt(best[0]);
  const N = 'http://www.w3.org/2000/svg', s = document.createElementNS(N, 'svg'), p = document.createElementNS(N, 'path');
  s.setAttribute('viewBox', `-4 -4 ${n + 8} ${n + 8}`); s.setAttribute('class', 'qr'); s.setAttribute('role', 'img'); s.setAttribute('aria-label', 'QR code with the WireGuard configuration'); s.setAttribute('shape-rendering', 'crispEdges');
  p.setAttribute('d', m.map((r, y) => r.map((c, x) => c ? `M${x} ${y}h1v1h-1z` : '').join('')).join('')); s.append(p); return s;
}

// --- start --------------------------------------------------------------------------------------
async function show() {
  clearInterval(timer); last = null;
  const k = location.hash.slice(1), p = pages[k] ? k : 'home';
  for (const a of $('nav').children) a.getAttribute('href') == '#' + p ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current');
  document.title = pages[p][0] + ' – ' + hello.name;
  try { await pages[p][1]() } catch (e) { if (cfg) put(h('p', { class: 'msg bad', role: 'alert' }, e.message), h('button', { onclick: show }, 'Try again')) }
}
const enter = async () => { await load(); st = await api('status'); $('top').hidden = $('nav').hidden = false; $('name').textContent = hello.name = cfg['sys.name']; await show(); $('main').focus() };
function login() {
  clearInterval(timer); $('top').hidden = $('nav').hidden = true;
  put(h('h1', {}, hello.name), form('Log in', [field('user', 'User name', 'text', { value: '', max: 32, auto: 'username' }), field('password', 'Password', 'pass', { value: '', auto: 'current-password' })], async v => { await api('login', v); hello.user = v.user; await enter() }, 'Log in'));
  $('main').querySelector('input').focus();
}
function setup() {
  const src = field('src', 'The internet comes from', [['dhcp', 'Cable (most places)'], ['pppoe', 'Cable with PPPoE login'], ['static', 'Cable with a fixed address'], ['wifi', 'Another Wi-Fi network']], { value: 'dhcp', help: 'The cable goes into the internet port of this router.' });
  const far = field('far', 'Let me manage this router from far away', 'check', { value: '0', help: 'Optional. Needs a server of your own. It can also be set up later on the System page.' }), t = h('div', { hidden: true }, field('text', 'Connection text', 'area', { value: '', help: TUN }), field('host', 'Server address and port', 'text', { value: '', hint: '203.0.113.5:51821', help: 'Only if it is not the one in the text.' }));
  far.querySelector('input').onchange = e => t.hidden = !e.target.checked;
  const part = (title, ...f) => h('fieldset', {}, h('legend', {}, title), f);
  put(h('h1', {}, 'Welcome'), h('p', {}, 'Internet sharing stays off until you have chosen your own passwords. This takes a minute. Everything can be changed later.'),
    form('Set up your router', [
      part('1. Your login for this page', field('user', 'User name', 'text', { value: 'admin', max: 32, auto: 'username' }), field('password', 'Password', 'pass', { value: '', auto: 'new-password', help: 'At least 10 characters. Three or four random words work well. Write it down.' }), field('again', 'The same again', 'pass', { value: '', auto: 'new-password' })),
      part('2. Internet', pick(src, parts())),
      part('3. Your own Wi-Fi', field('ssid', 'Wi-Fi name', 'text', { value: '', max: 32, hint: 'A8' }), field('key', 'Wi-Fi password', 'pass', { value: '', max: 63, auto: 'new-password', help: 'At least 8 characters, different from the password above.' })),
      part('4. Management from far away', far, t)],
      async v => {
        if (v.password != v.again) throw Error('The two passwords for this page are not the same');
        const of = p => Object.fromEntries(Object.entries(v).filter(([k, x]) => k.startsWith(p) && x));
        const net = v.src == 'wifi' ? { 'uplink.on': '1', ...of('uplink.') } : v.src == 'dhcp' ? {} : { 'wan.proto': v.src, ...(v.src == 'pppoe' ? { 'wan.user': v['wan.user'], 'wan.pass': v['wan.pass'] } : { 'wan.ip': v['wan.ip'], 'wan.gw': v['wan.gw'], 'wan.dns1': v['wan.dns1'], 'wan.dns2': v['wan.dns2'] }) };
        if (v.far == '1' && !v.text) throw Error('Paste the connection text, or switch off the management from far away');
        await api('setup', { user: v.user, password: v.password, ssid: v.ssid, key: v.key, ...net, ...(v.far == '1' ? { ...tunnel(v.text, v.host), 'mgmt.on': '1' } : {}) });
        hello.user = v.user || 'admin';
        wait('The router is set up.', h('span', {}, 'If this device is on the router’s Wi-Fi, join ', h('b', {}, v.ssid || 'A8'), ' with your new Wi-Fi password now. If this page does not continue then, open ', h('a', { href: location.origin + '/' }, location.origin), '.'), 4000);
      }, 'Finish'));
}
async function start() {
  try { hello = await api('hello') } catch (e) { return put(h('p', { class: 'msg bad' }, e.message), h('button', { onclick: start }, 'Try again')) }
  document.title = hello.name;
  if (!hello.setup) setup(); else if (hello.in) enter(); else login();
}
$('nav').append(...Object.entries(pages).map(([k, p]) => h('a', { href: '#' + k }, p[0])));
$('out').onclick = async () => { await api('logout').catch(() => { }); cfg = null; login() };
onhashchange = () => { if (cfg) show() };
start();
