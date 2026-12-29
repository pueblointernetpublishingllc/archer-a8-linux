# SPDX-License-Identifier: GPL-2.0-or-later
"""Python peers on the test wires: raw Ethernet sender/listener, NTP and plain DNS answers, a small
DHCPv6-PD + RA server, a PPPoE server. Written for these tests only."""
import ipaddress, os, socket, ssl, struct, threading, time
from lab import B, T, HUB, PORTS
def csum(b):
    if len(b) % 2: b += b'\0'
    x = sum(struct.unpack(f'>{len(b)//2}H', b))
    while x >> 16: x = (x & 0xffff) + (x >> 16)
    return ~x & 0xffff
mac = lambda m: bytes.fromhex(m.replace(':', ''))
ip4 = lambda a: socket.inet_aton(a); ip6 = lambda a: ipaddress.ip_address(a).packed
def l4(proto, src, dst, seg, at):
    n = len(src)
    ph = src + dst + (struct.pack('>BBH', 0, proto, len(seg)) if n == 4 else struct.pack('>IHBB', len(seg), 0, 0, proto))
    c = csum(ph + seg); c = c or 0xffff
    return seg[:at] + struct.pack('>H', c) + seg[at + 2:]
def udp(src, dst, sp, dp, d): return l4(17, src, dst, struct.pack('>HHHH', sp, dp, 8 + len(d), 0) + d, 6)
def tcpsyn(src, dst, sp, dp, flags=2): return l4(6, src, dst, struct.pack('>HHIIBBHHH', sp, dp, 1000, 0, 0x50, flags, 8192, 0, 0), 16)
def ipv4(src, dst, proto, p, ttl=64):
    h = struct.pack('>BBHHHBBH4s4s', 0x45, 0, 20 + len(p), 1, 0, ttl, proto, 0, src, dst); return h[:10] + struct.pack('>H', csum(h)) + h[12:] + p
def ipv6(src, dst, nh, p, hop=255): return struct.pack('>IHBB16s16s', 6 << 28, len(p), nh, hop, src, dst) + p

class Wire:
    """Station on a wire. handlers get every frame; seen keeps the last ones for the tests."""
    def __init__(s, port, mymac):
        s.port, s.mac, s.h, s.seen = port, mac(mymac), [], []; p = next(PORTS); HUB[port][p] = mymac
        s.s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.s.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4 << 20); s.s.bind(('127.0.0.1', p))
        threading.Thread(target=s.loop, daemon=True).start()
    def loop(s):
        while True:
            f = s.s.recv(65536)
            if f[6:12] == s.mac: continue
            s.seen.append((time.time(), f)); del s.seen[:-3000]
            for h in list(s.h):
                try: h(f)
                except Exception as e: open(T + '/net.err', 'a').write(f'{h}: {e!r}\n')
    def send(s, dst, et, p): s.s.sendto((dst if isinstance(dst, bytes) else mac(dst)) + s.mac + struct.pack('>H', et) + p, ('127.0.0.1', s.port))
    def count(s, f, since=0): return sum(1 for t, x in s.seen if t >= since and f(x))

class Isp:
    """Answers for 198.51.100.2: ARP; NTP at any address; plain DNS for 198.51.100.2; IPv6 on request"""
    IP = '198.51.100.2'; LL = 'fe80::1'
    def __init__(s, wire):
        s.w = wire; s.ntp = 0; s.dns = 0; s.timebase = None; s.pd = None; s.router_ll = None; s.pings = []; s.v6seen = []; s.mute = False; s.says = {}; s.asked = []; wire.h.append(s.frame)
    def frame(s, f):
        et = struct.unpack('>H', f[12:14])[0]
        if et == 0x806 and f[20:22] == b'\0\1' and f[38:42] == ip4(s.IP): s.w.send(f[6:12], 0x806, struct.pack('>HHBBH', 1, 0x800, 6, 4, 2) + s.w.mac + ip4(s.IP) + f[22:32])
        if et == 0x800 and f[:6] == s.w.mac:
            p = f[14:]; h = (p[0] & 15) * 4; src, dst = p[12:16], p[16:20]
            if p[9] == 17:
                sp, dp, n = struct.unpack('>HHH', p[h:h + 6]); d = p[h + 8:h + n]
                r = None
                if dp == 123 and len(d) >= 48 and not s.mute and s.at(dst): s.asked.append('.'.join(map(str, dst))); s.ntp += 1; r = b'\x24\x02\x06\xec' + b'\0' * 20 + d[40:48] + b'\0' * 8 + struct.pack('>II', int(s.at(dst)) + 2208988800 & 0xffffffff, 0)
                if dp == 53: s.dns += 1; r = dnsans(d)
                if r: s.w.send(f[6:12], 0x800, ipv4(dst, src, 17, udp(dst, src, dp, sp, r)))
        if et == 0x86dd and s.pd: s.v6(f, f[14:])
    def now(s): return s.timebase or time.time()
    def at(s, dst):
        """the time this server tells. says: address -> seconds it is off, None = it does not answer; '*' = all others"""
        o = s.says.get('.'.join(map(str, dst)), s.says.get('*', 0)); return None if o is None else s.now() + o
    def ra(s, to='ff02::1', dst='33:33:00:00:00:01'):
        b = struct.pack('>BBHBBHII', 134, 0, 0, 64, 0xc0, 1800, 0, 0) + b'\x01\x01' + s.w.mac
        s.w.send(dst, 0x86dd, ipv6(ip6(s.LL), ip6(to), 58, l4(58, ip6(s.LL), ip6(to), b, 2)))
    def v6(s, f, p):
        nh, src, dst, d = p[6], p[8:24], p[24:40], p[40:]
        me = ip6(s.LL)
        if nh == 58 and d[0] == 133: s.ra()
        if nh == 58 and d[0] == 135 and d[8:24] in (me, ip6('2001:db8:ffff::1')):
            b = struct.pack('>BBHI', 136, 0, 0, 0xe0000000) + d[8:24] + b'\x02\x01' + s.w.mac; s.w.send(f[6:12], 0x86dd, ipv6(d[8:24], src, 58, l4(58, d[8:24], src, b, 2)))
        if f[:6] == s.w.mac: s.v6seen.append(p); del s.v6seen[:-200]
        if nh == 58 and d[0] == 128 and f[:6] == s.w.mac: b = b'\x81\0\0\0' + d[4:]; s.w.send(f[6:12], 0x86dd, ipv6(dst, src, 58, l4(58, dst, src, b, 2)))
        if nh == 17 and d[2:4] == b'\x02\x23': # DHCPv6
            m = d[8:]; opt = {}; o = 4
            while o + 4 <= len(m): c, n = struct.unpack('>HH', m[o:o + 4]); opt[c] = m[o + 4:o + 4 + n]; o += 4 + n
            O = lambda c, x: struct.pack('>HH', c, len(x)) + x
            s.router_ll = str(ipaddress.ip_address(src)); s.router_mac = f[6:12]
            r = O(1, opt[1]) + O(2, b'\0\3\0\1' + s.w.mac) + O(23, ip6('2001:db8:ffff::53')) + O(7, b'\xff')
            if 3 in opt: r += O(3, opt[3][:4] + struct.pack('>II', 300, 500) + O(5, ip6('2001:db8:ffff::abcd') + struct.pack('>II', 600, 1200)))
            if 25 in opt: r += O(25, opt[25][:4] + struct.pack('>II', 300, 500) + O(26, struct.pack('>IIB', 600, 1200, s.pd[1]) + ip6(s.pd[0])))
            r = bytes([2 if m[0] == 1 else 7]) + m[1:4] + r
            s.w.send(f[6:12], 0x86dd, ipv6(me, src, 17, udp(me, src, 547, 546, r)))

def dnsans(q, table={'www.example.com': '93.184.215.5', 'good.example': '93.184.215.6', 'ads.example.com': '93.184.215.66', 'rebind.example.com': '192.168.77.1', 'lists.example': '93.184.215.5', 'vpn.example': '93.184.215.5'}):
    o, l = 12, []
    while q[o]: l.append(q[o + 1:o + 1 + q[o]].decode().lower()); o += 1 + q[o]
    n, t = '.'.join(l), struct.unpack('>H', q[o + 1:o + 3])[0]; e = o + 5; a = table.get(n)
    if a and t == 1: return q[:2] + b'\x81\x80\0\1\0\1\0\0\0\0' + q[12:e] + b'\xc0\x0c\0\1\0\1\0\0\0\x3c\0\4' + ip4(a)
    return q[:2] + (b'\x81\x80' if a else b'\x81\x83') + b'\0\1\0\0\0\0\0\0' + q[12:e]

class Dot:
    """DNS over TLS server for the relay in the ISP machine (container port 8853)"""
    def __init__(s, cert='good', port=8853): s.n = 0; s.fail = 0; s.port = port; s.cert(cert); s.l = socket.create_server(('127.0.0.1', port)); threading.Thread(target=s.loop, daemon=True).start()
    def cert(s, c): x = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); x.load_cert_chain(f'{B}/testkeys/{c}.pem', f'{B}/testkeys/{c}.key'); s.ctx = x
    def loop(s):
        while True: c, _ = s.l.accept(); threading.Thread(target=s.one, args=(c,), daemon=True).start()
    def drop(s):
        for c in getattr(s, 'open', []):
            try: c.shutdown(2)
            except OSError: pass
        s.open = []
    def one(s, c):
        try:
            c.settimeout(60); s.__dict__.setdefault('open', []); t = s.ctx.wrap_socket(c, server_side=True); s.open.append(t); f = t.makefile('rb'); s.ver = t.version()
            while h := f.read(2):
                q = f.read(struct.unpack('>H', h)[0]); a = dnsans(q); s.n += 1; t.sendall(struct.pack('>H', len(a)) + a)
        except Exception as e: s.fail += 1; s.err = repr(e)
        finally: c.close()
class Https:
    """serves one block list (container port 8443)"""
    def __init__(s, body, cert='list', port=8443): s.body = body; s.hits = 0; s.ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); s.ctx.load_cert_chain(f'{B}/testkeys/{cert}.pem', f'{B}/testkeys/{cert}.key'); s.l = socket.create_server(('127.0.0.1', port)); threading.Thread(target=s.loop, daemon=True).start()
    def loop(s):
        while True:
            c, _ = s.l.accept()
            try:
                c.settimeout(30); t = s.ctx.wrap_socket(c, server_side=True); r = b''
                while b'\r\n\r\n' not in r: r += t.recv(4096)
                s.hits += 1; s.req = r; t.sendall(b'HTTP/1.1 200 OK\r\nContent-Length: %d\r\nConnection: close\r\n\r\n' % len(s.body) + s.body); t.unwrap()
            except Exception as e: s.err = repr(e)
            finally: c.close()

class Pppoe:
    """PPPoE access concentrator with CHAP-MD5, IPCP and IPv6CP. Forwards nothing; answers ping, NTP and DNS."""
    def __init__(s, wire, user='me@isp', pw='s3cret "q" \\x', ip='100.64.7.9', gw='100.64.0.1'):
        s.w, s.user, s.pw, s.ip, s.gw = wire, user, pw, ip, gw; s.up = False; s.log = []; s.auth = None; s.pings = 0; s.v6 = False; wire.h.append(s.frame)
    def disc(s, dst, code, sid, tags): b = b''.join(struct.pack('>HH', t, len(v)) + v for t, v in tags); s.w.send(dst, 0x8863, struct.pack('>BBHH', 0x11, code, sid, len(b)) + b)
    def ppp(s, proto, p): p = struct.pack('>H', proto) + p; s.w.send(s.peer, 0x8864, struct.pack('>BBHH', 0x11, 0, 7, len(p)) + p)
    def ncp(s, proto, code, i, d=b''): s.ppp(proto, struct.pack('>BBH', code, i, 4 + len(d)) + d)
    def lcp(s):
        if s.opened: return
        s.ncp(0xc021, 1, 1, bytes([1, 4]) + struct.pack('>H', 1492) + bytes([3, 5, 0xc2, 0x23, 5, 5, 6, 1, 2, 3, 4])); t = threading.Timer(1, s.lcp); t.daemon = True; t.start()
    def frame(s, f):
        et = struct.unpack('>H', f[12:14])[0]
        if et == 0x8863:
            c, sid, n = struct.unpack('>xBHH', f[14:20]); t = []; o = 20
            while o < 20 + n: k, l = struct.unpack('>HH', f[o:o + 4]); t.append((k, f[o + 4:o + 4 + l])); o += 4 + l
            uniq = [(k, v) for k, v in t if k == 0x103]
            if c == 9: s.disc(f[6:12], 7, 0, [(0x101, b''), (0x102, b'test-ac'), (0x104, b'cookie')] + uniq)
            if c == 0x19 and f[:6] == s.w.mac: s.peer = f[6:12]; s.disc(s.peer, 0x65, 7, [(0x101, b'')] + uniq); s.log.append('session'); s.opened = False; s.lcp()
        if et == 0x8864 and f[:6] == s.w.mac:
            n = struct.unpack('>H', f[18:20])[0]; pr = struct.unpack('>H', f[20:22])[0]; p = f[22:20 + n]
            if pr in (0xc021, 0x8021, 0x8057, 0xc223): code, i, l = struct.unpack('>BBH', p[:4]); d = p[4:l]
            if pr == 0xc021:
                if code == 1: s.ncp(pr, 2, i, d)
                if code == 2: s.opened = True; s.chal = os.urandom(16); s.ppp(0xc223, struct.pack('>BBHB', 1, 9, 4 + 1 + 16 + 2, 16) + s.chal + b'ac')
                if code == 9: s.ncp(pr, 10, i, b'\1\2\3\4' + d[4:])
                if code == 5: s.ncp(pr, 6, i); s.up = False; s.log.append('term')
            if pr == 0xc223 and code == 2:
                import hashlib
                good = d[1:17] == hashlib.md5(b'\x09' + s.pw.encode() + s.chal).digest() and d[17:] == s.user.encode(); s.auth = good; s.log.append('auth ' + str(good))
                s.ppp(0xc223, struct.pack('>BBH', 3 if good else 4, i, 4))
                if good: s.ncp(0x8021, 1, 1, b'\3\6' + ip4(s.gw)); s.v6 and s.ncp(0x8057, 1, 1, b'\1\x0a\0\0\0\0\0\0\0\1')
            if pr == 0x8021:
                if code == 1:
                    o, bad = 0, b''; want = {3: s.ip, 129: '198.51.100.2', 131: '198.51.100.2'}; rej = b''
                    while o < len(d):
                        k, l = d[o], d[o + 1]
                        if k not in want: rej += d[o:o + l]
                        elif d[o + 2:o + 6] != ip4(want[k]): bad += bytes([k, 6]) + ip4(want[k])
                        o += l
                    s.ncp(pr, 4, i, rej) if rej else s.ncp(pr, 3, i, bad) if bad else (s.ncp(pr, 2, i, d), setattr(s, 'up', True), s.log.append('up'))
            if pr == 0x8057 and code == 1: s.ncp(pr, 2, i, d) if s.v6 else s.ppp(0xc021, struct.pack('>BBH', 8, 1, 6 + len(p)) + b'\x80\x57' + p)
            if pr == 0x21:
                h = (p[0] & 15) * 4; src, dst = p[12:16], p[16:20]
                if p[9] == 1 and p[h] == 8: s.pings += 1; s.src = socket.inet_ntoa(src); b = b'\0\0\0\0' + p[h + 4:]; s.ppp(0x21, ipv4(dst, src, 1, b[:2] + struct.pack('>H', csum(b)) + b[4:]))
                if p[9] == 17:
                    sp, dp, l = struct.unpack('>HHH', p[h:h + 6]); q = p[h + 8:h + l]
                    r = b'\x24\x02\x06\xec' + b'\0' * 20 + q[40:48] + b'\0' * 8 + struct.pack('>II', int(time.time()) + 2208988800 & 0xffffffff, 0) if dp == 123 else dnsans(q) if dp == 53 else None
                    if r: s.ppp(0x21, ipv4(dst, src, 17, udp(dst, src, dp, sp, r)))
