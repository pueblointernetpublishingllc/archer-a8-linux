# SPDX-License-Identifier: GPL-2.0-or-later
"""The router has no clock that runs without power. Wrong and missing time servers, and the management tunnel, whose hub refuses old handshakes."""
import sys; sys.path.insert(0, '/w/src/userspace/test')
from scene import *
DHCP, YEARS, HOURS20 = '198.51.100.2', 14 * 365 * 86400, 72000; HUB, ME = '10.0.9.1', '10.0.9.2'
RTC = ['-rtc', 'base=2026-12-24T00:00:00']	# the emulated machine would know the time otherwise
s = scene(says={DHCP: YEARS}, extra=RTC); r, v, w, I = s.r, s.v, s.w, s.I; off = lambda: int(r.sh('date +%s').split()[-1]) - time.time()
S = lambda: w('status')[1]
check('the clock gets set', until(lambda: S()['synced'], 60)); o = off(); check('a wrong time server from DHCP was asked first', I.asked[0] == DHCP, I.asked[:4]); check('and is not believed', abs(o) < 20, o)
check('two others were asked', len(set(I.asked) - {DHCP}) >= 2, I.asked)
sk, ck = [v.sh('wg genkey').strip().split()[-1] for _ in 'ab']; pub = lambda k: v.sh(f'echo {k} | wg pubkey').strip().split()[-1]
v.sh(f"echo {sk} > /tmp/sk; ip link add wgh type wireguard; wg set wgh listen-port 51821 private-key /tmp/sk peer {pub(ck)} allowed-ips {ME}/32; ip addr add {HUB}/32 dev wgh; ip link set wgh up; ip route add {ME}/32 dev wgh src {HUB}")
v.sh('mkdir -p /root /.ssh; dropbearkey -t ed25519 -f /tmp/hk >/dev/null 2>&1'); hkey = re.search(r'ssh-ed25519 \S+', v.sh('dropbearkey -y -f /tmp/hk'))[0]
seen = lambda: int((v.sh('wg show wgh latest-handshakes').split() or ['0'])[-1]); ssh = lambda: 'version' in v.sh(f"dbclient -y -y -T -i /tmp/hk root@{ME} 'a8 status' </dev/null 2>&1", 25)
# the time moves on by 20 hours: less than a day, so nothing is saved for that alone
I.says = {'*': HOURS20}; check('two servers that agree move the clock', until(lambda: abs(off() - HOURS20) < 20, 150, 3), off())
st = w('set', {'ssh.on': '1', 'ssh.key.0': hkey, 'mgmt.on': '1', 'mgmt.key': ck, 'mgmt.ip': ME, 'mgmt.hub': HUB, 'mgmt.peer': pub(sk), 'mgmt.host': '198.51.100.1:51821'}); check('tunnel on', st[0] == 200, st); check('SSH through the tunnel', until(ssh, 60, 2))
# planned restart, and no time server answers any more
I.says = {'*': None}; w('reboot'); r.wait('Restarting system', 60); r.stop(); t0 = seen()	# by the hub's clock
r = router(fresh=False, extra=RTC); shell(r); until(lambda: w('hello')[0] == 200, 30); w('login', {'password': PW}); o = off(); check('after the restart the clock goes on from where it was', abs(o - HOURS20) < 30, o)
check('without any time server the hub lets the router in again', until(lambda: seen() > t0 and ssh(), 90, 3), (seen(), t0)); check('the clock is not called set', not S()['synced'])
# one server alone, an hour ahead of us
I.says = {'*': None, DHCP: HOURS20 + 3600}; time.sleep(100); o = off(); check('one server alone is not believed at once', abs(o - HOURS20) < 30 and not S()['synced'], (o, I.asked[-3:]))
check('but after five minutes, better than none', until(lambda: abs(off() - HOURS20 - 3600) < 30, 420, 5), off()); l = json.dumps(w('log')[1]); check('and the log says so', 'nobody confirms' in l, l[-400:])
I.says = {'*': HOURS20}; check('back when two agree again', until(lambda: abs(off() - HOURS20) < 30, 200, 5), off())
print(f'{sum(x[1] for x in res)} of {len(res)} passed; failed: {[n for n, ok in res if not ok]}')
