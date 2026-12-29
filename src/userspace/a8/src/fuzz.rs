// SPDX-License-Identifier: GPL-2.0-or-later
//! Random mutation tests of everything that reads bytes from outside. FUZZ=<rounds> for longer runs.
//! They look for panics (all arithmetic and indexing is checked) and for settings that could smuggle
//! an extra line into a generated configuration file.
use crate::conf::{Conf, DEFS};
use crate::*;

struct R(u64);
impl R {
    fn n(&mut self, m: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % m.max(1)
    }
    fn mutate(&mut self, seeds: &[Vec<u8>], words: &[&[u8]]) -> Vec<u8> {
        let mut v = seeds[self.n(seeds.len())].clone();
        for _ in 0..1 + self.n(6) {
            let at = self.n(v.len() + 1);
            match self.n(8) {
                0 if at < v.len() => v[at] = self.n(256) as u8,
                1 if at < v.len() => v[at] ^= 1 << self.n(8),
                2 => v.truncate(at),
                3 => {
                    let e = (at + self.n(40)).min(v.len());
                    v.drain(at.min(e)..e);
                }
                4 => {
                    let e = (at + self.n(60)).min(v.len());
                    let c = v[at..e].to_vec();
                    let to = self.n(v.len() + 1);
                    v.splice(to..to, c);
                }
                5 if at + 4 <= v.len() => {
                    let x = [0u32, 1, 0xff, 0x7fff_ffff, u32::MAX, 0xffff_ff80][self.n(6)];
                    v[at..at + 4].copy_from_slice(&x.to_be_bytes())
                }
                _ => {
                    let w = words[self.n(words.len())];
                    v.splice(at..at, w.iter().copied());
                }
            }
        }
        v
    }
}
fn rounds() -> usize {
    std::env::var("FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000)
}
fn seed() -> R {
    R(std::env::var("SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0x9e37_79b9_7f4a_7c15))
}
const WORDS: &[&[u8]] = &[
    b"\n",
    b"\r\n",
    b"\0",
    b"|",
    b"=",
    b"\"",
    b"\\",
    b"\\u0000",
    b"\\ud800",
    b"/",
    b"-1",
    b"4294967296",
    b"0",
    b"255",
    b",",
    b":",
    b"#",
    b" ",
    b"\xff\xfe",
    b"{",
    b"}",
    b"[",
    b"Content-Length: ",
    b"Host: ",
    b"99999999999999999999",
    b"::",
    b"/32",
    b"/129",
    "\u{202e}".as_bytes(),
    "é".as_bytes(),
];
const CONF: &str = "setup.done=1\nadmin.pass=abc\nlan.ip=192.168.1.1/24\nwan.proto=pppoe\nwan.user=me@isp\nwan.pass=x\"y\\z\nwan.ip=1.2.3.4/24\nwan.gw=1.2.3.1\nwifi.ssid=Home é\nwifi.key=correct horse\nguest.on=1\nguest.ssid=G\nguest.key=guestguest\nhost.0=02:00:00:00:00:05|192.168.0.5|nas\ndev.0=02:00:00:00:00:05|My NAS|1\nfwd.0=1|web|tcp|80-90|192.168.0.5|0\nhole.0=1|x|udp|5000|2001:db8::5\ndns.mode=custom\ndns.custom=9.9.9.9|dns.quad9.net|\ndns.deny.0=ads.example.com\ndns.allow.3=ok.example\ndns.block=1\ndns.list.0=https://lists.example/a.txt\nwg.on=1\nwg.peer.0=1|phone|AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=||2\nvpn.on=1\nvpn.host=vpn.example:51820\nvpn.ip=10.0.0.2/32,fd00::2/128\nvpn.nets=0.0.0.0/0,::/0\nssh.on=1\nssh.key.0=ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA a@b\nssh.host=AAAA\n";

#[test]
fn settings() {
    let (mut r, mut accepted) = (seed(), 0);
    let ok = [
        "user",
        "group",
        "pid-file",
        "bind-dynamic",
        "interface",
        "no-hosts",
        "no-resolv",
        "localise-queries",
        "domain",
        "local",
        "domain-needed",
        "bogus-priv",
        "stop-dns-rebind",
        "cache-size",
        "edns-packet-max",
        "dns-forward-max",
        "min-port",
        "dhcp-authoritative",
        "dhcp-leasefile",
        "dhcp-lease-max",
        "quiet-ra",
        "no-ping",
        "interface-name",
        "dhcp-option",
        "dhcp-range",
        "dhcp-host",
        "enable-ra",
        "ra-param",
        "no-dhcp-interface",
        "address",
        "server",
        "bridge",
        "driver",
        "ctrl_interface",
        "logger_syslog",
        "logger_syslog_level",
        "logger_stdout",
        "country_code",
        "ieee80211d",
        "ieee80211n",
        "wmm_enabled",
        "max_num_sta",
        "hw_mode",
        "channel",
        "ieee80211h",
        "ieee80211ac",
        "ht_capab",
        "vht_capab",
        "vht_oper_chwidth",
        "vht_oper_centr_freq_seg0_idx",
        "ssid2",
        "utf8_ssid",
        "ignore_broadcast_ssid",
        "auth_algs",
        "wpa",
        "wpa_key_mgmt",
        "rsn_pairwise",
        "ieee80211w",
        "sae_pwe",
        "sae_require_mfp",
        "multicast_to_unicast",
        "wpa_passphrase",
        "sae_password",
        "bss",
        "ap_isolate",
        "plugin",
        "nic-eth0",
        "ifname",
        "nodetach",
        "nologfd",
        "noipdefault",
        "nodefaultroute",
        "usepeerdns",
        "hide-password",
        "noauth",
        "persist",
        "maxfail",
        "holdoff",
        "lcp-echo-interval",
        "lcp-echo-failure",
        "mtu",
        "mru",
        "password",
        "ip-up-script",
        "ip-down-script",
        "+ipv6",
        "ipv6-up-script",
        "dot",
        "plain",
        "vpn",
        "block",
        "deny",
        "allow",
    ];
    let ok: Vec<&str> = ok
        .into_iter()
        .chain([
            "network",
            "ssid",
            "psk",
            "country",
            "scan_ssid",
            "scan_freq",
            "freq_list",
            "proto",
            "key_mgmt",
            "pairwise",
            "group",
            "}",
        ])
        .collect();
    let up = CONF.replace("pppoe", "dhcp")
        + "uplink.on=1\nuplink.ssid=dd \"w\nuplink.key=pass \"#\\word\n";
    let mut seeds = vec![CONF.as_bytes().to_vec(), up.as_bytes().to_vec()];
    seeds.extend(up.lines().map(|l| l.as_bytes().to_vec()));
    for _ in 0..rounds() {
        let v = r.mutate(&seeds, WORDS);
        let t = String::from_utf8_lossy(&v);
        let (c, _) = Conf::parse(&t);
        for (k, v) in c.iter() {
            assert!(!v.contains(['\n', '\r', '\0']), "{k}={v:?}");
        }
        let (again, bad) = Conf::parse(&c.text());
        assert!(
            bad.is_empty() && again.text() == c.text(),
            "not stable: {:?}",
            c.text()
        );
        if c.consistent().is_err() {
            continue;
        }
        accepted += 1;
        let w = svc::Wan {
            dns: &["9.9.9.9".parse().unwrap()],
        };
        let mut s = vec![
            svc::dnsmasq(&c, &w, svc::own_dns(&c)),
            svc::dns(&c, &w),
            svc::web(&c),
        ];
        s.extend(svc::wan(&c, "eth0", 1500));
        s.extend(svc::dropbear(&c, c.get("mgmt.ip").parse().ok()));
        for five in [false, true] {
            s.extend(svc::hostapd(
                &c,
                &svc::Radio {
                    dev: "wlan0".into(),
                    phy: 0,
                    five,
                    auto: Some(if five { 36 } else { 1 }),
                    since: None,
                    chans: if five {
                        vec![36, 40, 149, 165]
                    } else {
                        (1..12).collect()
                    },
                },
                Some("12345678"),
                "ab",
            ))
        }
        if c.on("uplink.on") {
            let u = svc::uplink(&c, &[36, 157], "02:00:00:00:00:01");
            let t = String::from_utf8(u.files[0].text.clone()).unwrap();
            let t = t.split_once('\n').unwrap().1; // the first line is a comment
            assert!(
                t.lines().count() == 15 && t.contains("\nfreq_list=5180 5785\n"),
                "{t}"
            );
            s.push(svc::Spec {
                files: vec![svc::f("x.conf", t)],
                ..u
            });
        }
        for s in s {
            assert!(s.argv.iter().all(|a| !a.contains(['\0', '\n'])));
            for f in s.files.iter().filter(|f| f.path.ends_with(".conf")) {
                for l in String::from_utf8(f.text.clone()).unwrap().lines() {
                    let k = l.split(['=', ' ']).next().unwrap();
                    assert!(ok.contains(&k), "line {l:?} in {}", f.path);
                }
            }
        }
    }
    assert!(accepted > rounds() / 20, "only {accepted} usable inputs");
}
#[test]
fn every_key_refuses_line_breaks() {
    for d in DEFS {
        for v in ["a\nb", "1\n", "\n", "x\0y", "a\rb"] {
            let k = if d.max > 0 {
                format!("{}.0", d.key)
            } else {
                d.key.to_string()
            };
            let mut c = Conf::parse("").0;
            assert!(c.set(&k, v).is_err(), "{k} took {v:?}")
        }
    }
}
#[test]
fn requests() {
    let mut r = seed();
    let heads: Vec<Vec<u8>> = [&b"POST /api/login?x HTTP/1.1\r\nHost: 192.168.0.1\r\nCookie: x=1; a8s=ab12\r\nX-A8: 1\r\nOrigin: http://192.168.0.1\r\nContent-Length: 12"[..], b"GET / HTTP/1.0\r\nHost: [fe80::1]:80\r\nConnection: close"].map(<[u8]>::to_vec).to_vec();
    let js: Vec<Vec<u8>> = [
        &br#"{"a":"b\u00e9\n","wan.mtu":"1500","n":12,"t":true,"e":"\ud83d\ude00"}"#[..],
        b"{}",
        br#"{"password":"x"}"#,
    ]
    .map(<[u8]>::to_vec)
    .to_vec();
    for _ in 0..rounds() * 5 {
        if let Ok(q) = web::parse(&r.mutate(&heads, WORDS)) {
            web::host_ok(q.host, "router");
        }
        let j = r.mutate(&js, WORDS);
        if let Some(v) = json::flat(&String::from_utf8_lossy(&j)) {
            // whatever we understood must survive being written and read again
            let mut o = json::Obj::new();
            for (k, x) in &v {
                o.s(k, x);
            }
            assert_eq!(json::flat(&o.end()).as_ref(), Some(&v));
        }
    }
}
#[test]
fn images() {
    let mut r = seed();
    let good = image::tests::sample(0x2400);
    assert!(image::check(&good).is_ok());
    for _ in 0..rounds() {
        let v = r.mutate(std::slice::from_ref(&good), WORDS);
        if v != good
            && let Ok(i) = image::check(&v)
        {
            let f = image::for_flash(&v, &i);
            assert!(
                f.len() == i.len && f.len() <= flash::FW_LEN as usize && image::factory_check(&f)
            )
        }
    }
}
#[test]
fn packets() {
    let mut r = seed();
    let mut q = vec![0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 3];
    q.extend(b"www");
    q.push(7);
    q.extend(b"example");
    q.push(3);
    q.extend(b"com");
    q.extend([0, 0, 1, 0, 1, 0, 0, 41, 4, 208, 0, 0, 0, 0, 0, 0]);
    let line = vec![
        b"||ads.example.com^".to_vec(),
        b"0.0.0.0 x.example # c".to_vec(),
    ];
    let v6 = vec![b"2001:db8:0:100::/56,3600,7200 fd00::1/64,1,1".to_vec()];
    for _ in 0..rounds() * 5 {
        if let Some((n, l)) = dns::question(&r.mutate(std::slice::from_ref(&q), WORDS)) {
            dns::hash(&n);
            assert!(l >= 17)
        }
        dns::list_line(&String::from_utf8_lossy(&r.mutate(&line, WORDS)));
        core::sntp_time(&r.mutate(&[vec![0x24; 48]], WORDS), &[0x24; 8], 0);
        core::v6_fuzz(&String::from_utf8_lossy(&r.mutate(&v6, WORDS)));
    }
}
