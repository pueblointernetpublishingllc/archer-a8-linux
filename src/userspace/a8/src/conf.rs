// SPDX-License-Identifier: GPL-2.0-or-later
//! Settings: one table of allowed keys and types, a line based text format, and strict checks.
//! Nothing gets into the store, a generated file or a command line without passing `check`.
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

pub enum T {
    Int(u32, u32),
    Bool,
    One(&'static [&'static str]),
    Str(usize, usize),
    Host,
    Name,
    Ip4,
    Ip6,
    Cidr4(u8, u8),
    Net,
    Nets,
    Mac,
    Url,
    Key32,
    B64(usize),
    Ports,
    HostPort,
    SshKey,
    Opt(&'static T),
    Rec(&'static [T]),
}
/// Secret: shown to the UI as MASK. Internal: the web side can never set it directly.
#[derive(PartialEq)]
pub enum K {
    Open,
    Secret,
    Internal,
}
pub struct Def {
    pub key: &'static str,
    pub t: T,
    pub def: &'static str,
    pub k: K,
    pub max: u32,
}
pub const MASK: &str = "********";

const fn d(key: &'static str, t: T, def: &'static str) -> Def {
    Def {
        key,
        t,
        def,
        k: K::Open,
        max: 0,
    }
}
const fn s(key: &'static str, t: T) -> Def {
    Def {
        key,
        t,
        def: "",
        k: K::Secret,
        max: 0,
    }
}
const fn i(key: &'static str, t: T, def: &'static str) -> Def {
    Def {
        key,
        t,
        def,
        k: K::Internal,
        max: 0,
    }
}
const fn l(key: &'static str, t: T, max: u32) -> Def {
    Def {
        key,
        t,
        def: "",
        k: K::Open,
        max,
    }
}
use T::*;
const PROTO: T = One(&["tcp", "udp", "both"]);
/// Keys with max > 0 are lists: "key.0" .. "key.<max-1>". Records use '|' between fields.
pub static DEFS: &[Def] = &[
    i("setup.done", Bool, "0"),
    i("admin.pass", Str(0, 128), ""),
    i("admin.name", Str(1, 32), "admin"),
    i("time.last", Str(0, 12), ""),
    d("sys.name", Host, "router"),
    d("sys.console", Bool, "1"),
    d("lan.ip", Cidr4(16, 29), "192.168.77.1/24"),
    d("dhcp.on", Bool, "1"),
    d("dhcp.first", Int(2, 65000), "100"),
    d("dhcp.count", Int(1, 250), "150"),
    d("dhcp.lease", Int(300, 604800), "43200"),
    l("host", Rec(&[Mac, Ip4, Host]), 32),
    l("dev", Rec(&[Mac, Name, Bool]), 48),
    d("wan.proto", One(&["dhcp", "static", "pppoe"]), "dhcp"),
    d("wan.ip", Cidr4(1, 32), ""),
    d("wan.gw", Ip4, ""),
    d("wan.dns1", Ip4, ""),
    d("wan.dns2", Ip4, ""),
    d("wan.user", Str(1, 128), ""),
    s("wan.pass", Str(1, 128)),
    d("wan.vlan", Int(0, 4094), "0"),
    d("wan.mac", Mac, ""),
    d("wan.mtu", Int(1280, 1500), "1500"),
    d("wan.ip6", Bool, "1"),
    // the internet over somebody else's Wi-Fi, in place of the internet port; the radio of that band does nothing else then
    d("uplink.on", Bool, "0"),
    d("uplink.band", One(&["5", "2"]), "5"),
    d("uplink.ssid", Name, ""),
    s("uplink.key", Str(8, 63)),
    d("wifi.radio", Bool, "1"),
    i("radio.state", Str(0, 64), ""),
    d("wifi.ssid", Name, "A8"),
    d("wifi.ssid5", Opt(&Name), ""),
    s("wifi.key", Str(8, 63)),
    d("wifi.sec", One(&["wpa3", "mixed", "wpa2"]), "mixed"),
    d("wifi.on2", Bool, "1"),
    d("wifi.on5", Bool, "1"),
    d("wifi.hide", Bool, "0"),
    d(
        "wifi.chan2",
        One(&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11"]),
        "0",
    ),
    d(
        "wifi.chan5",
        One(&[
            "0", "36", "40", "44", "48", "149", "153", "157", "161", "165",
        ]),
        "0",
    ),
    d("wifi.width2", One(&["20", "40"]), "20"),
    d("wifi.width5", One(&["20", "40", "80"]), "80"),
    d("guest.on", Bool, "0"),
    d("guest.ssid", Name, "A8 Guest"),
    s("guest.key", Str(8, 63)),
    d("guest.ip", Cidr4(22, 28), "192.168.50.1/24"),
    d(
        "dns.mode",
        One(&["quad9", "cloudflare", "google", "custom", "isp"]),
        "quad9",
    ),
    d("dns.custom", Rec(&[Net, Opt(&Host), Opt(&Key32)]), ""),
    d("dns.force", Bool, "0"),
    d("dns.block", Bool, "0"),
    l("dns.list", Url, 4),
    l("dns.deny", Host, 64),
    l("dns.allow", Host, 64),
    l(
        "fwd",
        Rec(&[Bool, Name, PROTO, Ports, Ip4, Int(0, 65535)]),
        32,
    ),
    l("hole", Rec(&[Bool, Name, PROTO, Ports, Ip6]), 16),
    d("fw.ping", Bool, "0"),
    d("wg.on", Bool, "0"),
    d("wg.port", Int(1024, 65535), "51820"),
    d("wg.ip", Cidr4(24, 28), "10.8.0.1/24"),
    d("wg.host", Host, ""),
    i("wg.key", Key32, ""),
    l(
        "wg.peer",
        Rec(&[Bool, Name, Key32, Opt(&Key32), Int(2, 254)]),
        16,
    ),
    d("vpn.on", Bool, "0"),
    d("vpn.all", Bool, "1"),
    s("vpn.key", Key32),
    d("vpn.ip", Nets, ""),
    d("vpn.peer", Key32, ""),
    s("vpn.psk", Key32),
    d("vpn.host", HostPort, ""),
    d("vpn.nets", Nets, "0.0.0.0/0"),
    d("vpn.dns", Nets, ""),
    // the owner's way in from elsewhere: the router calls a fixed address, and only SSH from that one machine comes back
    d("mgmt.on", Bool, "0"),
    s("mgmt.key", Key32),
    d("mgmt.ip", Ip4, ""),
    d("mgmt.hub", Ip4, ""),
    d("mgmt.peer", Key32, ""),
    s("mgmt.psk", Key32),
    d("mgmt.host", HostPort, ""),
    d("sqm.on", Bool, "0"),
    d("sqm.down", Int(0, 1000000), "0"),
    d("sqm.up", Int(0, 1000000), "0"),
    d("ssh.on", Bool, "0"),
    l("ssh.key", SshKey, 4),
    i("ssh.host", B64(2048), ""),
    i("tls.key", B64(1024), ""),
    i("tls.cert", B64(2048), ""),
];

pub fn find(key: &str) -> Option<&'static Def> {
    if let Some(d) = DEFS.iter().find(|d| d.max == 0 && d.key == key) {
        return Some(d);
    }
    let (k, n) = key.rsplit_once('.')?;
    let d = DEFS.iter().find(|d| d.max > 0 && d.key == k)?;
    (!n.is_empty()
        && n.len() <= 2
        && n.bytes().all(|c| c.is_ascii_digit())
        && !(n.len() > 1 && n.starts_with('0'))
        && n.parse::<u32>().ok()? < d.max)
        .then_some(d)
}
fn need(b: bool, m: &'static str) -> Result<(), &'static str> {
    if b { Ok(()) } else { Err(m) }
}
fn int(v: &str) -> Option<u32> {
    if v.len() > 10 || v.is_empty() || !v.bytes().all(|c| c.is_ascii_digit()) {
        None
    } else {
        v.parse().ok()
    }
}
fn host(v: &str) -> bool {
    v.len() <= 253
        && v.split('.').all(|l| {
            (1..=63).contains(&l.len())
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        })
}
/// Can a certificate prove this name? The TLS library only compares names with a dot and a letter in the last part.
fn provable(v: &str) -> bool {
    v.rsplit_once('.')
        .is_some_and(|(_, l)| l.bytes().any(|c| c.is_ascii_alphabetic()) && !l.contains('_'))
}
pub fn cidr(v: &str) -> Option<(IpAddr, u8)> {
    let (a, p) = v.split_once('/')?;
    let (a, p) = (a.parse::<IpAddr>().ok()?, int(p)?);
    (p <= if a.is_ipv4() { 32 } else { 128 }).then_some((a, p as u8))
}
pub fn cidr4(v: &str) -> Option<(Ipv4Addr, u8)> {
    match cidr(v)? {
        (IpAddr::V4(a), p) => Some((a, p)),
        _ => None,
    }
}
pub fn mac(v: &str) -> Option<[u8; 6]> {
    let mut o = [0; 6];
    let mut it = v.split(':');
    for b in &mut o {
        let p = it.next()?;
        if p.len() != 2 || !p.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        *b = u8::from_str_radix(p, 16).ok()?
    }
    (it.next().is_none() && o[0] & 1 == 0 && o != [0; 6]).then_some(o)
}
pub fn ports(v: &str) -> Option<(u16, u16)> {
    let (a, b) = v.split_once('-').unwrap_or((v, v));
    let (a, b) = (u16::try_from(int(a)?).ok()?, u16::try_from(int(b)?).ok()?);
    (a > 0 && a <= b).then_some((a, b))
}
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if b.len() % 4 != 0 {
        return None;
    }
    let pad = b.iter().rev().take_while(|c| **c == b'=').count();
    if pad > 2 {
        return None;
    }
    let mut o = Vec::with_capacity(b.len() / 4 * 3);
    let (mut acc, mut n) = (0u32, 0);
    for c in &b[..b.len() - pad] {
        let v = match c {
            b'A'..=b'Z' => c - 65,
            b'a'..=b'z' => c - 71,
            b'0'..=b'9' => c + 4,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = acc << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            o.push((acc >> n) as u8);
            acc &= (1 << n) - 1
        }
    }
    (acc == 0).then_some(o)
}
pub fn b64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                A[(v >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            })
        }
    }
    s
}
pub fn key32(v: &str) -> Option<[u8; 32]> {
    if v.len() != 44 {
        None
    } else {
        unb64(v)?.try_into().ok()
    }
}
/// (host, port) of "name:port", "1.2.3.4:port" or "[v6]:port"
pub fn hostport(v: &str) -> Option<(&str, u16)> {
    let (h, p) = v.rsplit_once(':')?;
    let p = u16::try_from(int(p)?).ok().filter(|p| *p > 0)?;
    if let Some(a) = h.strip_prefix('[') {
        let a = a.strip_suffix(']')?;
        a.parse::<Ipv6Addr>().ok()?;
        return Some((a, p));
    }
    host(h).then_some((h, p))
}

pub fn check(t: &T, v: &str) -> Result<(), &'static str> {
    // applies to every type: one line, no control characters
    need(
        !v.chars().any(|c| c.is_control()),
        "contains a control character",
    )?;
    match t {
        Int(a, b) => need(
            int(v).is_some_and(|x| (*a..=*b).contains(&x)),
            "is not a number in the allowed range",
        ),
        Bool => need(v == "0" || v == "1", "must be on or off"),
        One(o) => need(o.contains(&v), "is not one of the choices"),
        Str(a, b) => need((*a..=*b).contains(&v.len()), "has the wrong length"),
        Host => need(host(v), "may only use letters, digits and dashes"),
        Name => need(
            (1..=32).contains(&v.len())
                && !v.contains('|')
                && !v.starts_with(' ')
                && !v.ends_with(' '),
            "must be 1 to 32 characters, without |",
        ),
        Ip4 => need(
            v.parse::<Ipv4Addr>()
                .is_ok_and(|a| !a.is_unspecified() && !a.is_broadcast() && !a.is_multicast()),
            "is not an IPv4 address",
        ),
        Ip6 => need(
            v.parse::<Ipv6Addr>()
                .is_ok_and(|a| !a.is_unspecified() && !a.is_multicast()),
            "is not an IPv6 address",
        ),
        Cidr4(a, b) => need(
            cidr4(v).is_some_and(|(_, p)| (*a..=*b).contains(&p)),
            "is not an address with prefix length, like 192.168.77.1/24",
        ),
        Net => need(v.parse::<IpAddr>().is_ok(), "is not an IP address"),
        Nets => need(
            v.len() <= 400 && v.split(',').all(|n| cidr(n.trim()).is_some()),
            "is not a list of networks",
        ),
        Mac => need(mac(v).is_some(), "is not a hardware (MAC) address"),
        Url => need(
            v.len() <= 200
                && v.strip_prefix("https://").is_some_and(|r| {
                    let (h, p) = r.split_once('/').unwrap_or((r, ""));
                    host(h) && h.contains('.') && p.bytes().all(|c| c.is_ascii_graphic())
                }),
            "must be an https:// address",
        ),
        Key32 => need(key32(v).is_some(), "is not a valid key"),
        B64(n) => need(v.len() <= *n && unb64(v).is_some(), "is not valid base64"),
        Ports => need(
            ports(v).is_some(),
            "is not a port or a range like 5000-5010",
        ),
        HostPort => need(hostport(v).is_some(), "must look like name:port"),
        SshKey => {
            let mut p = v.splitn(3, ' ');
            let ty = p.next().unwrap_or("");
            need(
                v.len() <= 800
                    && [
                        "ssh-ed25519",
                        "ssh-rsa",
                        "ecdsa-sha2-nistp256",
                        "ecdsa-sha2-nistp384",
                        "ecdsa-sha2-nistp521",
                        "sk-ssh-ed25519@openssh.com",
                        "sk-ecdsa-sha2-nistp256@openssh.com",
                    ]
                    .contains(&ty)
                    && p.next().and_then(unb64).is_some_and(|b| {
                        b.len() > 8 + ty.len() && b[4..].starts_with(ty.as_bytes())
                    }),
                "is not an SSH public key",
            )
        }
        Opt(t) => {
            if v.is_empty() {
                Ok(())
            } else {
                check(t, v)
            }
        }
        Rec(f) => {
            let p: Vec<&str> = v.split('|').collect();
            need(p.len() == f.len(), "has the wrong number of fields")?;
            f.iter().zip(p).try_for_each(|(t, v)| check(t, v))
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Conf(BTreeMap<String, String>);
pub const MAX_TEXT: usize = 40960 - 64;
impl Conf {
    /// Value or default.
    pub fn get(&self, k: &str) -> &str {
        self.0
            .get(k)
            .map(String::as_str)
            .unwrap_or_else(|| find(k).map_or("", |d| d.def))
    }
    pub fn on(&self, k: &str) -> bool {
        self.get(k) == "1"
    }
    pub fn num(&self, k: &str) -> u32 {
        self.get(k).parse().unwrap_or(0)
    }
    pub fn list<'a>(&'a self, k: &'a str) -> impl Iterator<Item = (u32, &'a str)> {
        let max = DEFS.iter().find(|d| d.key == k).map_or(0, |d| d.max);
        (0..max).filter_map(move |n| self.0.get(&format!("{k}.{n}")).map(|v| (n, v.as_str())))
    }
    pub fn recs<'a>(&'a self, k: &'a str) -> impl Iterator<Item = (u32, Vec<&'a str>)> {
        self.list(k).map(|(n, v)| (n, v.split('|').collect()))
    }
    /// Set one value after checking it. Empty removes it (back to the default).
    pub fn set(&mut self, k: &str, v: &str) -> Result<(), String> {
        let d = find(k).ok_or("unknown setting")?;
        if v.is_empty() || (d.max == 0 && v == d.def) {
            self.0.remove(k);
            return Ok(());
        }
        check(&d.t, v).map_err(|m| format!("{k} {m}"))?;
        self.0.insert(k.to_string(), v.to_string());
        Ok(())
    }
    /// Read the text form. Lines that are unknown or invalid are skipped and reported.
    pub fn parse(text: &str) -> (Conf, Vec<String>) {
        let (mut c, mut bad) = (Conf::default(), Vec::new());
        for l in text.lines() {
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            match l.split_once('=') {
                Some((k, v)) => {
                    if let Err(m) = c.set(k, v) {
                        bad.push(if find(k).is_some() {
                            m
                        } else {
                            "unknown setting skipped".into()
                        })
                    }
                }
                None => bad.push("line without =".into()),
            }
        }
        (c, bad)
    }
    pub fn text(&self) -> String {
        self.0.iter().fold(String::new(), |mut s, (k, v)| {
            s += k;
            s.push('=');
            s += v;
            s.push('\n');
            s
        })
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Servers whose certificate could not be checked are refused when they are entered. Not part of `consistent`: that
    /// one also looks at stored settings, and would put the home network back to its defaults because of a name.
    pub fn servers(&self, old: &Conf) -> Result<(), String> {
        let new = |k: &str| self.get(k) != old.get(k);
        let custom: Vec<&str> = self.get("dns.custom").split('|').collect();
        if self.get("dns.mode") == "custom"
            && (new("dns.mode") || new("dns.custom"))
            && matches!(custom[..], [_, name, ""] if !name.is_empty() && !provable(name))
        {
            return Err("the DNS server needs its full name, like dns.example.net, or a key pin: its certificate is checked against it".into());
        }
        for (_, u) in self.list("dns.list") {
            let host = u.trim_start_matches("https://").split('/').next();
            if old.list("dns.list").all(|o| o.1 != u) && !host.is_some_and(provable) {
                return Err("a block list needs a server with a full name, its certificate is checked against it".into());
            }
        }
        Ok(())
    }
    /// Checks that involve more than one setting.
    pub fn consistent(&self) -> Result<(), String> {
        let net = |k: &str| cidr4(self.get(k)).map(|(a, p)| (u32::from(a), p));
        let mut nets = vec![("home network", net("lan.ip"))];
        if self.on("guest.on") {
            nets.push(("guest network", net("guest.ip")))
        }
        if self.on("wg.on") {
            nets.push(("WireGuard network", net("wg.ip")))
        }
        if self.get("wan.proto") == "static" {
            nets.push(("internet address", net("wan.ip")))
        }
        if self.on("mgmt.on") {
            for (n, k) in [("tunnel address", "mgmt.ip"), ("tunnel hub", "mgmt.hub")] {
                nets.push((
                    n,
                    self.get(k).parse().ok().map(|a: Ipv4Addr| (a.into(), 32)),
                ))
            }
        }
        for (i, (n, a)) in nets.iter().enumerate() {
            let Some((a, p)) = a else {
                return Err(format!("the {n} has no address"));
            };
            let m = mask(*p);
            if *p < 31 && (a & !m == 0 || a & !m == !m) {
                return Err(format!("the {n} address is reserved in its own subnet"));
            }
            for (o, b) in &nets[..i] {
                if let Some((b, q)) = b {
                    let m = mask(*p.min(q));
                    if a & m == b & m {
                        return Err(format!("the {n} and the {o} overlap"));
                    }
                }
            }
        }
        if let Some((_, p)) = net("lan.ip")
            && self
                .num("dhcp.first")
                .saturating_add(self.num("dhcp.count"))
                >= !mask(p)
        {
            return Err("the automatic address range does not fit in the home network".into());
        }
        match self.get("wan.proto") {
            "static" if self.get("wan.gw").is_empty() => {
                return Err("a fixed internet address needs a gateway".into());
            }
            "pppoe" if self.get("wan.user").is_empty() || self.get("wan.pass").is_empty() => {
                return Err("PPPoE needs a user name and password".into());
            }
            _ => {}
        }
        if self.on("uplink.on") {
            if self.get("uplink.ssid").is_empty() || self.get("uplink.key").is_empty() {
                return Err(
                    "internet over Wi-Fi needs the name and the password of that network".into(),
                );
            }
            if self.get("wan.proto") == "pppoe" || self.num("wan.vlan") > 0 {
                return Err(
                    "PPPoE and VLAN numbers only work on the internet port, not over Wi-Fi".into(),
                );
            }
        }
        if self.on("guest.on") && self.get("guest.key").is_empty() {
            return Err("the guest network needs a password".into());
        }
        if self.on("vpn.on")
            && ["vpn.key", "vpn.ip", "vpn.peer", "vpn.host"]
                .iter()
                .any(|k| self.get(k).is_empty())
        {
            return Err("the VPN connection is missing its keys, address or server".into());
        }
        if self.on("mgmt.on") {
            if ["mgmt.key", "mgmt.peer"]
                .iter()
                .any(|k| self.get(k).is_empty())
                || self.get("mgmt.host").parse::<SocketAddr>().is_err()
            {
                return Err(
                    "the management tunnel needs its keys and a server given as address:port"
                        .into(),
                );
            }
            if !self.on("ssh.on") {
                return Err("the management tunnel is of no use without SSH".into());
            }
        }
        if self.on("ssh.on") && self.list("ssh.key").next().is_none() {
            return Err("SSH needs at least one key".into());
        }
        if self.get("dns.mode") == "custom" && self.get("dns.custom").is_empty() {
            return Err("the custom DNS server is missing".into());
        }
        if self.text().len() > MAX_TEXT {
            return Err("too many settings for the flash area".into());
        }
        Ok(())
    }
}
pub fn mask(p: u8) -> u32 {
    if p == 0 {
        0
    } else {
        u32::MAX << (32 - p as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_are_valid() {
        for d in DEFS {
            if d.max == 0 && !d.def.is_empty() {
                assert!(check(&d.t, d.def).is_ok(), "{}", d.key)
            }
        }
        assert!(Conf::default().consistent().is_ok())
    }
    #[test]
    fn injection_is_refused() {
        let mut c = Conf::default();
        for (k, v) in [
            ("wifi.ssid", "a\nwpa=0"),
            ("sys.name", "a;reboot"),
            ("sys.name", "$(x)"),
            ("fwd.0", "1|a|tcp|80|1.2.3.4|80\nx=1"),
            ("fwd.32", "1|a|tcp|80|1.2.3.4|80"),
            ("fwd.0", "1|a|tcp|80|1.2.3.4|80|9"),
            ("host.0", "aa:bb:cc:dd:ee:ff|1.2.3.4|x,y"),
            ("dns.list.0", "http://a.b/c"),
            ("dns.list.0", "https://a.b/c d"),
            ("wan.mac", "01:00:00:00:00:00"),
            ("ssh.key.0", "command=\"x\" ssh-ed25519 AAAA"),
            ("nope", "1"),
            ("fwd.01", "1|a|tcp|80|1.2.3.4|80"),
            ("lan.ip", "192.168.0.1/33"),
            ("wg.port", "+51820"),
        ] {
            assert!(c.set(k, v).is_err(), "{k}={v}")
        }
        assert!(c == Conf::default());
    }
    #[test]
    fn names_a_certificate_can_prove() {
        let old = Conf::default();
        for (v, good) in [
            ("9.9.9.9|dns.quad9.net|", true),
            ("9.9.9.9||", true), // not encrypted
            ("9.9.9.9|9.9.9.9|", false),
            ("9.9.9.9|quad9|", false),
            ("9.9.9.9|dns.x_y|", false),
        ] {
            let mut c = Conf::default();
            c.set("dns.custom", v).unwrap();
            assert!(c.servers(&old).is_ok(), "not in use: {v}");
            c.set("dns.mode", "custom").unwrap();
            assert_eq!(c.servers(&old).is_ok(), good, "{v}");
            assert!(
                c.consistent().is_ok() && c.servers(&c).is_ok(),
                "stored: {v}"
            )
        }
        let mut c = Conf::default();
        c.set("dns.mode", "custom").unwrap();
        let pin = b64(&[7; 32]);
        c.set("dns.custom", &format!("9.9.9.9|quad9|{pin}"))
            .unwrap();
        assert!(c.servers(&old).is_ok());
        c.set("dns.list.0", "https://192.0.2.1/a.txt").unwrap();
        assert!(c.servers(&old).is_err());
        c.set("dns.list.0", "https://lists.example/a.txt").unwrap();
        assert!(c.servers(&old).is_ok())
    }
    #[test]
    fn round_trip() {
        let mut c = Conf::default();
        for (k, v) in [
            ("wifi.ssid", "Käse = gut"),
            ("fwd.3", "1|web|tcp|80-90|192.168.0.5|0"),
            ("wan.pass", "a=b|c\\\"d"),
            ("vpn.host", "[2001:db8::1]:51820"),
        ] {
            c.set(k, v).unwrap()
        }
        let (d, bad) = Conf::parse(&c.text());
        assert!(c == d && bad.is_empty());
        for n in 0..40 {
            let b: Vec<u8> = (0..n).map(|x| (x * 37) as u8).collect();
            assert_eq!(unb64(&b64(&b)).unwrap(), b)
        }
    }
    #[test]
    fn uplink() {
        let mut c = Conf::default();
        c.set("uplink.on", "1").unwrap();
        assert!(c.consistent().is_err());
        c.set("uplink.ssid", "dd wrt").unwrap();
        assert!(c.consistent().is_err());
        assert!(c.set("uplink.key", "short").is_err() && c.set("uplink.band", "6").is_err());
        c.set("uplink.key", "long enough").unwrap();
        assert!(c.consistent().is_ok());
        c.set("wan.vlan", "7").unwrap();
        assert!(c.consistent().is_err());
    }
    /// Settings saved by firmware 0.1, whose home address was 192.168.0.1: a value equal to the default was never stored.
    #[test]
    fn old_settings() {
        let (c, bad) =
            Conf::parse("setup.done=1\nadmin.pass=x\nwifi.ssid=A8\nwifi.key=correct horse\n");
        assert!(bad.is_empty() && c.get("lan.ip") == "192.168.77.1/24" && c.consistent().is_ok());
        for a in ["192.168.0.1/24", "192.168.5.1/24"] {
            let (c, bad) = Conf::parse(&format!("setup.done=1\nlan.ip={a}\n"));
            assert!(bad.is_empty() && c.get("lan.ip") == a && c.text().contains(a))
        }
    }
    #[test]
    fn management_tunnel() {
        let mut c = Conf::default();
        let k = b64(&[7; 32]);
        for (n, v) in [
            ("ssh.key.0", "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGFh"),
            ("ssh.on", "1"),
            ("mgmt.key", k.as_str()),
            ("mgmt.peer", k.as_str()),
            ("mgmt.ip", "10.0.9.2"),
            ("mgmt.hub", "10.0.9.1"),
            ("mgmt.host", "198.51.100.1:51821"),
            ("mgmt.on", "1"),
        ] {
            c.set(n, v).unwrap()
        }
        assert_eq!(c.consistent(), Ok(()));
        for (n, bad) in [
            ("ssh.on", "0"),
            ("mgmt.key", ""),
            ("mgmt.ip", ""),
            ("mgmt.hub", "10.0.9.2"),
            ("mgmt.ip", "192.168.77.9"),
            ("mgmt.host", "hub.example:51821"), // a name would need a lookup first
        ] {
            let mut d = c.clone();
            d.set(n, bad).unwrap();
            assert!(d.consistent().is_err(), "{n}={bad}")
        }
    }
    #[test]
    fn overlap() {
        let mut c = Conf::default();
        c.set("wg.on", "1").unwrap();
        c.set("wg.ip", "192.168.77.7/24").unwrap();
        assert!(c.consistent().is_err())
    }
}
