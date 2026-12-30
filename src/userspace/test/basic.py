# SPDX-License-Identifier: GPL-2.0-or-later
"""Main scenario: first boot, set-up, DHCP, DNS, NAT, firewall, web security, persistence.
Run:  ./dk python3 -u test/basic.py"""
import sys; sys.path.insert(0, '/w/src/userspace/test')
from scene import *
PW, KEY = 'blue tractor sings', 'wifi for everyone'
wan = Wire(5001, '02:00:00:00:00:99'); lan = Wire(5002, '02:00:00:00:00:98'); I = Isp(wan)
dot = Dot('good'); lists = Https(b'# test list\n0.0.0.0 ads.example.com\n||tracker.example^\n' + b''.join(b'0.0.0.0 h%d.bad.example\n' % i for i in range(20000)))
r = router(); v = isp_vm(); c = client_vm()
isp_up(v); client_up(c); shell(r)
for a, n in ('', 'VFP'), (' 1', 'NEON'): r.sh('/mnt/fpu' + a); check(f'the test machine has no {n}: such an instruction kills a program', r.rc == 132, r.rc)
o = r.sh('/mnt/busybox grep Features /proc/cpuinfo'); check('the kernel reports no VFP or NEON', 'half' in o and not re.search('vfp|neon', o), o)
w = Web()
L1 = lease(c); check('client gets an address, router and DNS', L1.get('ip', '').startswith('192.168.77.') and L1['router'] == L1['dns'] == '192.168.77.1', L1)
check('web page answers', until(lambda: w('hello')[0] == 200, 20))
# --- before set-up
st, j = w('hello'); check('first boot asks for set-up', j.get('setup') is False, j)
until(lambda: json.loads(r.sh("a8 status").split(' ', 1)[1])['wan']['ip'], 30)
print(r.sh("a8 status"))
o = c.sh('nslookup anything.example 192.168.77.1'); check('before set-up every name leads to the router', 'Name:\tanything.example\nAddress: 192.168.77.1' in o, o)
c.sh('wget -T 4 -O - http://93.184.215.5/'); check('before set-up nothing is shared to the internet', c.rc != 0)
for cmd in ('config', 'status', 'devices', 'log', 'set', 'backup', 'reboot', 'flash', 'factory', 'wgpeer', 'passwd', 'upload', 'image', 'ev'): 
    s_, b = w(cmd, {'wan.proto': 'dhcp'}); check(f'before set-up "{cmd}" is refused', s_ in (401, 403, 404, 400) and s_ != 200, (s_, b))
check('login before set-up refused', w('login', {'password': ''})[0] == 409)
for bad in ('', 'short', 'aaaaaaaaaaaaaa', 'password1234', 'xx' + PIN + 'yy'): check(f'weak admin password {bad!r} refused', w('setup', {'password': bad, 'key': KEY})[0] == 400)
full = {'user': 'chef', 'password': PW, 'ssid': 'Haus é', 'key': KEY}
for n, x in {'an unknown setting': {'nosuch': '1'}, 'an internal setting': {'setup.done': '1'}, 'a stored password': {'admin.pass': 'x'}, 'PPPoE without a password': {'wan.proto': 'pppoe', 'wan.user': 'me'}, 'another Wi-Fi without its name': {'uplink.on': '1'}, 'a tunnel without keys': {'mgmt.on': '1', 'ssh.on': '1'}, 'a user name of 40 characters': {'user': 'x' * 40}, 'a line break': {'user': 'a\nb'}}.items():
    s_, b = w('setup', {**full, **x}); check(f'set-up with {n} is refused', s_ in (400, 403), (s_, b))
check('a refused set-up leaves nothing behind', w('hello')[1]['setup'] is False and w('config')[0] == 401)
st, j = w('setup', {**full, 'sys.name': 'router', 'wan.mtu': '1492'}); check('set-up works', st == 200, j); check('with other settings in the same step', w('config')[1]['wan.mtu'] == '1492'); w('set', {'wan.mtu': '1500'})
n = Web(); check('the user name counts', [n('login', {'password': PW, **u})[0] for u in ({}, {'user': 'admin'}, {'user': 'chef'})] == [401, 401, 200]); check('it is told inside a session only', 'user' not in Web()('hello')[1] and w('hello')[1].get('user') == 'chef')
check('a new user name needs the password', w('passwd', {'old': 'wrong wrong', 'user': 'admin', 'password': PW})[0] == 401); check('user name changed', w('passwd', {'old': PW, 'user': 'admin', 'password': PW})[0] == 200 and Web()('login', {'password': PW})[0] == 200)
check('session cookie is HttpOnly and SameSite', all(x in w.setc for x in ('HttpOnly', 'SameSite=Strict')), w.setc)
check('set-up cannot be repeated', w('setup', {'password': 'other long password', 'key': KEY})[0] == 409)
# --- internet
page = until(lambda: (lambda o: o if 'you are' in o else None)(c.sh('wget -T 5 -q -O - http://93.184.215.5/')), 30)
check('after set-up the client reaches the internet', page); check('through address translation', page and 'you are 198.51.100.5' in page, page)
wip = json.loads(r.sh("a8 status").split(' ', 1)[1])['wan']['ip']; print('wan ip', wip)
check('clock set by NTP', until(lambda: w('status')[1]['synced'], 30), I.ntp)
# --- DNS
def ns(n, srv='192.168.77.1'): return c.sh(f'nslookup -type=a {n} {srv}', 15)
o = until(lambda: (lambda o: o if '93.184.215.5' in o else None)(ns('www.example.com')), 30); check('names resolve', o, '' if o else ns('www.example.com')); check('through encrypted DNS', dot.n > 0, (dot.n, dot.fail)); check('not through the provider', I.dns == 0, I.dns); print('TLS', getattr(dot, 'ver', '?'))
check('private addresses in public answers are dropped', 'Address: 192.168.77.1\n' not in ns('rebind.example.com'))
check('router name resolves', 'Address: 192.168.77.1\n' in ns('router.lan'))
dot.cert('evil'); dot.drop(); f0, n0 = dot.fail, dot.n
# --- inbound
def syn(dst, port, sport=40000): # from the provider's side, straight to the router
    m = wan_mac; t = time.time(); wan.send(m, 0x800, ipv4(ip4('198.51.100.2'), ip4(dst), 6, tcpsyn(ip4('198.51.100.2'), ip4(dst), sport, port))); time.sleep(.25)
    a = [f for ts, f in wan.seen if ts >= t and f[6:12] == m and f[12:14] == b'\x08\0' and f[23] == 6 and f[34:36] == struct.pack('>H', port)]
    return (f'{a[0][47]:#x}' if a else None)
wan_mac = mac(MAC + '11')
check('open TCP ports seen from the internet: none', not [p for p in (21, 22, 23, 53, 80, 443, 5353, 8080, 51820) if syn(wip, p)])
t0 = time.time(); wan.send(wan_mac, 0x800, ipv4(ip4('198.51.100.2'), ip4(wip), 1, (lambda b: b[:2] + struct.pack('>H', csum(b)) + b[4:])(b'\x08\0\0\0\0\1\0\1abcd'))); time.sleep(.4)
check('no ping answer to the internet', not wan.count(lambda f: f[6:12] == wan_mac and f[12:14] == b'\x08\0' and f[23] == 1 and f[34] == 0, t0))
t0 = time.time(); wan.send(wan_mac, 0x800, ipv4(ip4('198.51.100.2'), ip4(L1['ip']), 6, tcpsyn(ip4('198.51.100.2'), ip4(L1['ip']), 40001, 80))); wan.send(wan_mac, 0x800, ipv4(ip4('192.168.77.77'), ip4(L1['ip']), 17, udp(ip4('192.168.77.77'), ip4(L1['ip']), 5, 5, b'spoof'))); time.sleep(.5)
check('packets for inside addresses arriving from outside do not pass', not lan.count(lambda f: f[12:14] == b'\x08\0' and f[26:30] in (ip4('198.51.100.2'), ip4('192.168.77.77')) and f[23] in (6, 17), t0))
# --- port forward
serve(c, 7000, 'hello-from-inside')
check('port forward saved', w('set', {'fwd.0': f"1|test|tcp|8000|{L1['ip']}|7000"})[0] == 200); time.sleep(2.5)
o = v.sh(f'wget -T 5 -q -O - http://{wip}:8000/', 12); check('port forward works from outside', 'hello-from-inside' in o, o)
check('forwarded port answers, neighbour port does not', syn(wip, 8000) == '0x12' and not syn(wip, 8001))
o = c.sh(f'wget -T 5 -q -O - http://{wip}:8000/', 12); check('and from inside through the outside address', 'hello-from-inside' in o, o)
# --- web page security
A = lambda **h: w.raw('POST', '/api/set', b'{"sys.name":"evil"}', h)[0]
check('without the custom header refused', w.raw('POST', '/api/set', b'{"sys.name":"evil"}', {'X-A8': None})[0] in (400, 403))
check('foreign Origin refused', w.raw('POST', '/api/set', b'{"sys.name":"evil"}', {'Origin': 'http://evil.example'})[0] == 403)
check('foreign Host refused (DNS rebinding)', w.raw('GET', '/', b'', {'Host': 'evil.example'})[0] in (400, 403, 421))
check('GET cannot change anything', w.raw('GET', '/api/set')[0] in (404, 405))
n = Web(); check('no session: refused', n('config')[0] == 401); n.cookie = 'a8s=' + '0' * 64; check('invented session: refused', n('config')[0] == 401)
check('unknown path 404', w.raw('GET', '/../../etc/passwd')[0] in (400, 404))
for k, val in {'lan.ip': '192.168.77.1', 'wan.mtu': '99999', 'nosuch': '1', 'wifi.ssid': 'x\ny', 'sys.name': '$(reboot)', 'host.0': '02:00:00:00:00:01|192.168.77.9|a b', 'dns.deny.0': '-x', 'admin.pass': 'x', 'wg.key': 'x', 'setup.done': '0', 'fwd.99': 'x', 'fwd.1': '1|a|tcp|0|1.2.3.4|0'}.items():
    s_, b = w('set', {k: val}); check(f'bad value refused: {k}={val!r}', s_ in (400, 403), (s_, b))
g = w('config')[1]; check('secrets are masked', g['wifi.key'] == MASK if (MASK := '********') else 0); check('internal values never shown', not any(k in g for k in ('admin.pass', 'tls.key', 'ssh.host', 'wg.key')))
check('security headers', "default-src 'none'" in w.hdr['Content-Security-Policy'] and w.hdr['X-Frame-Options'] == 'DENY')
b0 = Web()
print('login attempts', [b0('login', {'password': f'wrong password {i}'})[0] for i in range(7)])
t0 = time.time(); s_, b = b0('login', {'password': PW}); check('guessing is slowed down, even the right password must wait', s_ == 429, b)
# ever new addresses: everybody unknown has to wait, but not the owner, who has logged in from this address before
time.sleep(max(0, 31 - (time.time() - t0))); w2 = Web(); check('after the pause the right password works', w2('login', {'password': PW})[0] == 200)
home = L1['ip']; got = strangers(c, home); source(c, 30); s_, b = b0('login', {'password': PW}); check('new addresses do not help with guessing', got.count(401) >= 12 and s_ == 429, (got, b)); check('no new session from that', b0('config')[0] == 401)
source(c, home.split('.')[-1]); st, b = w('flash', {'password': PW}); check('meanwhile the owner can confirm with the password in an open session', st == 400 and 'upload' in str(b), (st, b))
w2 = Web(); check('and log in again from a known address', w2('login', {'password': PW})[0] == 200)
st = [w2('flash', {'password': f'wrong {i}'})[0] for i in range(6)]; check('guessing inside a session is still slowed down', st == [401] * 5 + [429], st); source(c, 30); b = b0('login', {'password': PW}); check('and does not make others wait longer', b[0] == 200 or int(re.search(r'wait (\d+)', b[1]['error'])[1]) <= 60, b)
check('one minute later the right password works from a new address', until(lambda: b0('login', {'password': PW})[0] == 200, 75, 5)); source(c, home.split('.')[-1]); check('old address again', w('config')[0] == 200); b0 = Web()
t = Web(tls=True); check('HTTPS works', t('hello')[0] == 200)
# --- unknown certificate authority
time.sleep(1); print('dot fail', dot.fail - f0, getattr(dot, 'err', ''), r.sh('a8 log')[-600:])
o = ns('good.example'); check('DNS server with a false certificate is not believed', '93.184.215.6' not in o and dot.n == n0, (o[-120:], dot.n - n0))
for name in ('9.9.9.9', 'quad9'): check(f'"{name}" as the name of an encrypted server is refused, no certificate can prove it', w('set', {'dns.mode': 'custom', 'dns.custom': f'9.9.9.9|{name}|'})[0] == 400)
dot.cert('wrongname'); dot.drop(); n0 = dot.n; time.sleep(3); o = ns('other.example'); check('DNS server with the certificate of another server is not believed', dot.n == n0, dot.n - n0)
dot.cert('good'); o = until(lambda: '93.184.215.6' in ns('good.example'), 70, 2); check('and it recovers when the certificate is right again', o)
# --- block list
check('block list on', w('set', {'dns.block': '1', 'dns.list.0': 'https://lists.example/hosts.txt', 'dns.deny.0': 'denied.example'})[0] == 200)
o = until(lambda: w('status')[1].get('dns', {}).get('names', 0) > 20000, 60); check('list of 20,000 names loaded over HTTPS', o, w('status')[1].get('dns')); time.sleep(1)
o = ns('ads.example.com'); check('listed name blocked', '93.184.215.66' not in o, o[-150:]); check('other names still work', '93.184.215.5' in ns('www.example.com'))
print(r.sh('free; ps -o pid,user,rss,args | grep -v "\\["'))
# --- persistence
check('name changed', w('set', {'sys.name': 'casa', 'lan.ip': '192.168.77.1/24'})[0] == 200)
o = r.sh('a8 log')
check('reboot accepted', w('reboot')[0] == 200); time.sleep(4)
if r.p.poll() is None: until(lambda: r.p.poll() is not None, 15)
r = router(fresh=False); shell(r); until(lambda: Web()('hello')[0] == 200, 30)
w2 = Web(); s_, j = w2('hello'); check('settings survive a restart', j.get('setup') and j.get('name') == 'casa', j)
check('old session is gone', w('config')[0] == 401); check('login works after restart', w2('login', {'password': PW})[0] == 200); check('port forward still there', w2('config')[1].get('fwd.0', '').startswith('1|test'))
check('internet works after restart', until(lambda: 'you are' in c.sh('wget -T 5 -q -O - http://93.184.215.5/'), 40))
print(r.sh('a8 log')); print(f'{sum(x[1] for x in res)} of {len(res)} passed; failed: {[n for n, ok in res if not ok]}')
