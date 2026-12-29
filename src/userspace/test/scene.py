# SPDX-License-Identifier: GPL-2.0-or-later
"""Starts the machines and offers an HTTP client for the router's page."""
import http.client, json, re, ssl, time
from lab import *
from net import *
so = lambda: {'lib/ld-musl-arm.so.1': rd(O + '/libc.so'), 'lib/libc.so': '->ld-musl-arm.so.1'}
def serve(v, port, text, name='web'):
    """tiny web server in a test machine; text may use $TCPREMOTEADDR"""
    v.sh("cat > /bin/%s <<'X'\n#!/bin/sh\nwhile read a && [ ${#a} -gt 1 ]; do :; done\nprintf \"HTTP/1.0 200 OK\\r\\n\\r\\n%s\\n\"\nX" % (name, text)); v.sh('chmod +x /bin/%s; tcpsvd 0 %d /bin/%s 2>/dev/null &' % (name, port, name))
def isp_vm(files={}):
    return VM('isp', ['-initrd', initrd('isp', {**so(), 'bin/dnsmasq': rd(O + '/dnsmasq'), 'bin/dbclient': rd(O + '/ssh-test'), 'bin/dropbearkey': '->dbclient', **files}), '-append', 'console=ttyAMA0 quiet mac80211_hwsim.radios=0 rdinit=/init', *nic(5001, '02:00:00:00:00:b1'), *slirp()])
def isp_up(v):
    v.wait('READY', 60); time.sleep(.5)
    v.sh('for i in /sys/class/net/eth*; do case $(cat $i/address) in *b1) W=${i##*/};; *) U=${i##*/};; esac; done; ip link set $W up; ip link set $U up; ip addr add 10.0.2.15/24 dev $U; echo 1 > /proc/sys/net/ipv4/ip_forward; ip addr add 198.51.100.1/24 dev $W')
    v.sh('for a in 93.184.215.5 93.184.215.6 93.184.215.66 9.9.9.9 149.112.112.112; do ip addr add $a/32 dev lo; done; for n in 162.159.200.0/24 216.239.35.0/24 129.6.15.0/24; do ip route add $n via 198.51.100.2; done')
    v.sh('dnsmasq -u root -p 0 -i $W --dhcp-range=198.51.100.50,198.51.100.60,255.255.255.0,600 --dhcp-option=3,198.51.100.1 --dhcp-option=6,198.51.100.2 --dhcp-option=42,198.51.100.2 -l /tmp/leases -x /tmp/dm.pid')
    serve(v, 80, 'you are $TCPREMOTEADDR')
    v.sh('tcpsvd 9.9.9.9 853 nc 10.0.2.2 8853 & tcpsvd 149.112.112.112 853 nc 10.0.2.2 8853 & tcpsvd 93.184.215.5 443 nc 10.0.2.2 8443 & sleep 0')
def client_vm(): return VM('client', ['-initrd', initrd('client', {'bin/dbclient': rd(O + '/ssh-test'), 'bin/dropbearkey': '->dbclient'}), '-append', 'console=ttyAMA0 quiet mac80211_hwsim.radios=0 rdinit=/init', *nic(5002, '02:00:00:00:00:c1'), *slirp(',hostfwd=tcp:127.0.0.1:8080-:8080,hostfwd=tcp:127.0.0.1:8444-:8444,hostfwd=tcp:127.0.0.1:2222-:2222')])
def client_up(v, ip='192.168.77.1'):
    v.wait('READY', 60); time.sleep(.5)
    v.sh('for i in /sys/class/net/eth*; do case $(cat $i/address) in *c1) L=${i##*/};; *) U=${i##*/};; esac; done; ip link set $U up; ip addr add 10.0.2.15/24 dev $U; echo 0 > /proc/sys/net/ipv6/conf/$U/accept_ra; ip -6 route flush dev $U; ip link set $L up')
    v.sh('tcpsvd -c 40 0 8080 nc %s 80 & tcpsvd -c 40 0 8444 nc %s 443 & tcpsvd 0 2222 nc %s 22 & sleep 0' % (ip, ip, ip))
def lease(v, t=40): o = v.sh('ip link set $L up; udhcpc -i $L -s /bin/lease -n -q -t 8 -T 2 >/dev/null 2>&1; cat /tmp/lease', t); return dict(x.split('=', 1) for x in re.findall(r'(\w+=[^\n]*?)(?= \w+=|\n|$)', o))

class Web:
    def __init__(s, host='192.168.77.1', tls=False): s.cookie = None; s.host = host; s.tls = tls
    def raw(s, method, path, body=b'', headers=None, t=30):
        c = http.client.HTTPSConnection('127.0.0.1', 8444, timeout=t, context=ssl._create_unverified_context()) if s.tls else http.client.HTTPConnection('127.0.0.1', 8080, timeout=t)
        h = {'Host': s.host, 'X-A8': '1'}
        if s.cookie: h['Cookie'] = s.cookie
        h.update(headers or {}); h = {k: v for k, v in h.items() if v is not None}
        c.putrequest(method, path, skip_host=True, skip_accept_encoding=True)
        if method == 'POST': h.setdefault('Content-Length', str(len(body)))
        for k, v in h.items(): c.putheader(k, v)
        c.endheaders(); 
        if body: c.send(body)
        r = c.getresponse(); d = r.read(); s.hdr = r.headers
        if sc := r.headers.get('Set-Cookie'): s.setc = sc; s.cookie = sc.split(';')[0]
        c.close(); return r.status, d
    def __call__(s, cmd, data=None, **kw):
        st, d = s.raw('POST', '/api/' + cmd, data if isinstance(data, bytes) else json.dumps(data or {}).encode(), **kw)
        try: return st, json.loads(d)
        except ValueError: return st, d
def until(f, t=40, every=.5):
    end = time.time() + t; e = None
    while time.time() < end:
        try:
            if v := f(): return v
        except Exception as x: e = x
        time.sleep(every)
    return None
res = []
def check(name, cond, info=''): res.append((name, bool(cond))); print(('PASS ' if cond else 'FAIL ') + name + (f'   [{info}]' if info != '' and (not cond or len(str(info)) < 90) else ''))

PW, KEY = 'blue tractor sings', 'wifi for everyone'
def source(c, n): # the client machine speaks with another address of the home network from now on
    c.sh(f"ip addr add 192.168.77.{n}/24 dev $L 2>/dev/null; ip route flush 192.168.77.0/24; ip route add 192.168.77.0/24 dev $L src 192.168.77.{n}; ip route replace default via 192.168.77.1")
def strangers(c, home):
    """guess passwords from ever new addresses until the router stops everybody; answers so far. The client has its old address again afterwards."""
    b, got = Web(), []
    for n in range(21, 29):
        source(c, n); got += [b('login', {'password': f'wrong password {n} {i}'})[0] for i in range(4)]
        if 429 in got: break
    source(c, home.split('.')[-1]); return got
class Scene: pass
def scene(setup=True, isp=True, files={}, says={}, **kw):	# files: extra ones for the provider's machine; says: see Isp.at
    s = Scene(); s.wan = Wire(5001, '02:00:00:00:00:99'); s.lan = Wire(5002, '02:00:00:00:00:98'); s.I = Isp(s.wan); s.I.says = dict(says); s.dot = Dot('good')
    s.r = router(**kw); s.c = client_vm()
    if isp: s.v = isp_vm(files); isp_up(s.v)
    client_up(s.c); shell(s.r); s.L = lease(s.c); s.w = Web(); until(lambda: s.w('hello')[0] == 200, 20)
    if setup: print('setup', s.w('setup', {'password': PW, 'ssid': 'Haus', 'key': KEY}))
    if setup and isp: print('online', until(lambda: s.w('status')[1]['wan']['ip'], 30))
    return s
