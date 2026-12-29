// SPDX-License-Identifier: GPL-2.0-or-later
//! Service supervisor and the generated configuration of each upstream program.
//! Every program gets an argument list and files in /run; no shell is involved anywhere.
use crate::conf::{self, Conf};
use crate::sys;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq)]
pub struct FileSpec {
    pub path: String,
    pub text: Vec<u8>,
    pub mode: u32,
    /** program notices changes by itself */
    pub live: bool,
}
#[derive(Clone, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub argv: Vec<String>,
    pub files: Vec<FileSpec>,
    pub oom: i32,
}
pub struct Running {
    pub spec: Spec,
    child: Option<Child>,
    since: Instant,
    fails: u32,
    pub starts: u32,
}

pub fn write(path: &str, data: &[u8], mode: u32) -> std::io::Result<()> {
    let t = format!("{path}.tmp");
    let _ = fs::remove_file(&t);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&t)?
        .write_all(data)?;
    fs::rename(t, path)
}
pub fn f(path: &str, text: impl Into<Vec<u8>>) -> FileSpec {
    FileSpec {
        path: path.into(),
        text: text.into(),
        mode: 0o600,
        live: false,
    }
}
pub fn spec(name: &'static str, oom: i32, argv: &[&str], files: Vec<FileSpec>) -> Spec {
    Spec {
        name,
        argv: argv.iter().map(|s| s.to_string()).collect(),
        files,
        oom,
    }
}

pub fn command(argv: &[String], out: Option<Stdio>, err: Option<Stdio>) -> Command {
    let mut c = Command::new(&argv[0]);
    c.args(&argv[1..])
        .env_clear()
        .env("PATH", "/sbin:/bin")
        .stdin(Stdio::null())
        .stdout(out.unwrap_or(Stdio::null()))
        .stderr(err.unwrap_or(Stdio::null()))
        .current_dir("/");
    sys::child_setup(&mut c);
    c
}
impl Running {
    fn new(spec: Spec) -> Running {
        Running {
            spec,
            child: None,
            since: Instant::now(),
            fails: 0,
            starts: 0,
        }
    }
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(|c| c.id())
    }
    fn start(&mut self, log: &impl Fn() -> Option<Stdio>) {
        for f in &self.spec.files {
            if let Err(e) = write(&f.path, &f.text, f.mode) {
                crate::log(&format!("{}: {e}", f.path))
            }
        }
        self.since = Instant::now();
        self.starts += 1;
        match command(&self.spec.argv, log(), log()).spawn() {
            Ok(c) => {
                let _ = fs::write(
                    format!("/proc/{}/oom_score_adj", c.id()),
                    self.spec.oom.to_string(),
                );
                self.child = Some(c)
            }
            Err(e) => {
                crate::log(&format!("cannot start {}: {e}", self.spec.name));
                self.fails += 1
            }
        }
    }
    fn stop(&mut self) {
        let Some(mut c) = self.child.take() else {
            return;
        };
        sys::sig(c.id() as i32, sys::TERM);
        for _ in 0..150 {
            if !matches!(c.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20))
        }
        let _ = c.kill();
        let _ = c.wait();
    }
}
/// Bring the set of running programs in line with `want`. Unchanged ones are not touched.
pub fn reconcile(run: &mut Vec<Running>, want: Vec<Spec>, log: &impl Fn() -> Option<Stdio>) {
    run.retain_mut(|r| {
        if want.iter().any(|w| w.name == r.spec.name) {
            true
        } else {
            r.stop();
            false
        }
    });
    for w in want {
        match run.iter_mut().find(|r| r.spec.name == w.name) {
            Some(r) if r.spec == w => {}
            Some(r) => {
                let hard = |s: &Spec| {
                    (
                        s.argv.clone(),
                        s.files
                            .iter()
                            .filter(|f| !f.live)
                            .cloned()
                            .collect::<Vec<_>>(),
                    )
                };
                if hard(&r.spec) == hard(&w) {
                    for f in w.files.iter().filter(|f| f.live) {
                        let _ = write(&f.path, &f.text, f.mode);
                    }
                    r.spec = w
                } else {
                    r.stop();
                    r.spec = w;
                    r.fails = 0;
                    r.start(log)
                }
            }
            None => {
                let mut r = Running::new(w);
                r.start(log);
                run.push(r)
            }
        }
    }
}
/// Restart whatever died, waiting longer after each quick failure (1 s up to 1 min).
pub fn check(run: &mut [Running], log: &impl Fn() -> Option<Stdio>) {
    for r in run {
        if let Some(c) = &mut r.child {
            match c.try_wait() {
                Ok(None) => {
                    if r.fails > 0 && r.since.elapsed() > Duration::from_secs(60) {
                        r.fails = 0
                    }
                    continue;
                }
                s => {
                    crate::log(&format!(
                        "{} stopped ({}); restarting",
                        r.spec.name,
                        s.ok().flatten().map_or("?".into(), |s| s.to_string())
                    ));
                    r.child = None;
                    r.fails += 1;
                    r.since = Instant::now()
                }
            }
        }
        if r.since.elapsed() >= Duration::from_secs((1 << r.fails.min(6)).min(60) / 2) {
            r.start(log)
        }
    }
}
/// Stop these programs, all of them, and only then start them again.
pub fn again(run: &mut [Running], names: &[&str], log: &impl Fn() -> Option<Stdio>) {
    let mut on = |go: &mut dyn FnMut(&mut Running)| {
        run.iter_mut()
            .filter(|r| names.contains(&r.spec.name.as_ref()))
            .for_each(go)
    };
    on(&mut |r| r.stop());
    on(&mut |r| r.start(log))
}
pub fn stop_all(run: &mut Vec<Running>) {
    for r in run.iter_mut().rev() {
        r.stop()
    }
    run.clear()
}

// --- generators ------------------------------------------------------------------------------
pub fn hexs(s: &str) -> String {
    s.bytes().fold(String::new(), |mut o, b| {
        for n in [b >> 4, b & 15] {
            o.push(char::from_digit(n as u32, 16).unwrap_or('0'))
        }
        o
    })
}
/// The radio is only used under the US rules. This is not a setting on purpose.
pub const COUNTRY: &str = "US";
pub struct Wan<'a> {
    pub dns: &'a [IpAddr],
}
pub fn lan(c: &Conf) -> (Ipv4Addr, u8) {
    conf::cidr4(c.get("lan.ip")).unwrap_or((Ipv4Addr::new(192, 168, 77, 1), 24))
}
fn at(net: (Ipv4Addr, u8), n: u32) -> Ipv4Addr {
    Ipv4Addr::from((u32::from(net.0) & conf::mask(net.1)) + n)
}

pub fn dnsmasq(c: &Conf, w: &Wan, own_dns: bool) -> Spec {
    let ready = c.on("setup.done");
    let (l, name) = (lan(c), c.get("sys.name"));
    let mut t = format!(
        "user=dnsmasq\ngroup=dnsmasq\npid-file=/run/dnsmasq/pid\nbind-dynamic\ninterface=br-lan\nno-hosts\nno-resolv\nlocalise-queries\ndomain=lan\nlocal=/lan/\ndomain-needed\nbogus-priv\nstop-dns-rebind\ncache-size=500\nedns-packet-max=1232\ndns-forward-max=100\nmin-port=1024\ndhcp-authoritative\ndhcp-leasefile=/run/dnsmasq/leases\ndhcp-lease-max=200\nquiet-ra\nno-ping\ninterface-name={name}.lan,br-lan\ninterface-name={name},br-lan\ndhcp-option=option:domain-search,lan\n"
    );
    if c.on("dhcp.on") {
        let (a, n) = (c.num("dhcp.first"), c.num("dhcp.count"));
        t += &format!(
            "dhcp-range=set:lan,{},{},{},{}\n",
            at(l, a),
            at(l, a + n - 1),
            Ipv4Addr::from(conf::mask(l.1)),
            c.num("dhcp.lease")
        );
        for (_, r) in c.recs("host") {
            t += &format!("dhcp-host={},{},{}\n", r[0], r[1], r[2])
        }
    }
    if c.on("wan.ip6") && ready {
        t += "enable-ra\nra-param=br-lan,60,1800\ndhcp-range=set:lan,::,constructor:br-lan,ra-stateless,ra-names,64,3600\n"
    }
    if c.on("guest.on")
        && ready
        && let Some(g) = conf::cidr4(c.get("guest.ip"))
    {
        let top = !conf::mask(g.1);
        t += &format!(
            "interface=br-guest\ndhcp-range=set:guest,{},{},{},3600\ndhcp-option=tag:guest,option:dns-server,{}\n",
            at(g, 10.min(top - 2)),
            at(g, (top - 1).min(200)),
            Ipv4Addr::from(conf::mask(g.1)),
            g.0
        );
        if c.on("wan.ip6") {
            t += "dhcp-range=set:guest,::,constructor:br-guest,ra-stateless,64,3600\n"
        }
    }
    if c.on("wg.on") && ready {
        t += "interface=wg0\nno-dhcp-interface=wg0\n"
    }
    if !ready {
        t += &format!("address=/#/{}\n", l.0)
    }
    // until set-up is done, every name leads to the set-up page
    else if own_dns {
        t += "server=127.0.0.1#5353\n"
    } else {
        for d in w.dns {
            t += &format!("server={d}\n")
        }
    }
    spec(
        "dnsmasq",
        0,
        &["/sbin/dnsmasq", "-k", "-C", "/run/a8/dnsmasq.conf"],
        vec![f("/run/a8/dnsmasq.conf", t)],
    )
}
/// Everything goes through the VPN, or nowhere.
pub fn only_vpn(c: &Conf) -> bool {
    c.on("setup.done") && c.on("vpn.on") && c.on("vpn.all")
}
/// Encrypted DNS or block lists need our own forwarder; plain ISP DNS does not. With everything in the VPN
/// it is needed too: the kernel sends the lookups of its user into the tunnel.
pub fn own_dns(c: &Conf) -> bool {
    c.on("setup.done") && (c.get("dns.mode") != "isp" || c.on("dns.block") || only_vpn(c))
}
/// The servers to ask, one line each. `vpn`: they are asked through the VPN, where those of the internet provider do not answer.
pub fn upstreams(c: &Conf, w: &Wan, vpn: bool) -> String {
    let mut t = String::new();
    let dot = |l: &[(&str, &str)]| {
        l.iter()
            .fold(String::new(), |s, (ip, n)| s + &format!("dot {ip} {n}\n"))
    };
    let theirs: Vec<IpAddr> = c
        .get("vpn.dns")
        .split(',')
        .filter_map(|n| conf::cidr(n.trim()))
        .map(|n| n.0)
        .collect();
    match c.get("dns.mode") {
        "isp" if vpn && !theirs.is_empty() => {
            for d in theirs {
                t += &format!("plain {d}\n")
            }
        }
        m if m == "quad9" || (vpn && m == "isp") => {
            t += &dot(&[
                ("9.9.9.9", "dns.quad9.net"),
                ("149.112.112.112", "dns.quad9.net"),
            ])
        }
        "cloudflare" => {
            t += &dot(&[
                ("1.1.1.1", "cloudflare-dns.com"),
                ("1.0.0.1", "cloudflare-dns.com"),
            ])
        }
        "google" => t += &dot(&[("8.8.8.8", "dns.google"), ("8.8.4.4", "dns.google")]),
        "custom" => {
            if let [ip, name, pin] = c.get("dns.custom").split('|').collect::<Vec<_>>()[..] {
                t += &if name.is_empty() && pin.is_empty() {
                    format!("plain {ip}\n")
                } else {
                    format!(
                        "dot {ip} {} {pin}\n",
                        if name.is_empty() { ip } else { name }
                    )
                }
            }
        }
        _ => {
            for d in w.dns {
                t += &format!("plain {d}\n")
            }
        }
    }
    t
}
pub fn dns(c: &Conf, w: &Wan) -> Spec {
    let vpn = only_vpn(c);
    let mut t = upstreams(c, w, vpn);
    if vpn {
        t += "vpn 1\n"
    }
    if c.on("dns.block") {
        t += "block 1\n"
    }
    for k in ["deny", "allow"] {
        for (_, d) in c.list(if k == "deny" { "dns.deny" } else { "dns.allow" }) {
            t += &format!("{k} {d}\n")
        }
    }
    spec(
        "dns",
        200,
        &["/sbin/a8", "dns"],
        vec![FileSpec {
            live: true,
            mode: 0o644,
            ..f(crate::dns::CONF, t)
        }],
    )
}
/// Internet client for the chosen connection type; none for a fixed address.
pub fn wan(c: &Conf, phys: &str, mtu: u32) -> Option<Spec> {
    match c.get("wan.proto") {
        "dhcp" => Some(spec(
            "dhcp4",
            0,
            &[
                "/bin/udhcpc",
                "-f",
                "-i",
                phys,
                "-s",
                "/sbin/a8-dhcp4",
                "-t",
                "5",
                "-T",
                "3",
                "-A",
                "8",
                "-x",
                &format!("hostname:{}", c.get("sys.name")),
                "-O",
                "ntpsrv",
                "-O",
                "mtu",
            ],
            vec![],
        )),
        "pppoe" => {
            let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
            let t = format!(
                "plugin pppoe.so\nnic-{phys}\nifname ppp0\nnodetach\nnologfd\nnoipdefault\nnodefaultroute\nusepeerdns\nhide-password\nnoauth\npersist\nmaxfail 0\nholdoff 5\nlcp-echo-interval 20\nlcp-echo-failure 5\nmtu {m}\nmru {m}\nuser \"{}\"\npassword \"{}\"\nip-up-script /sbin/a8-ppp-up\nip-down-script /sbin/a8-ppp-down\n{}",
                q(c.get("wan.user")),
                q(c.get("wan.pass")),
                if c.on("wan.ip6") {
                    "+ipv6\nipv6-up-script /sbin/a8-ppp-up6\n"
                } else {
                    ""
                },
                m = mtu.min(1492)
            );
            Some(spec(
                "pppoe",
                0,
                &["/sbin/pppd", "file", "/run/a8/ppp.conf"],
                vec![f("/run/a8/ppp.conf", t)],
            ))
        }
        _ => None,
    }
}
pub fn dhcp6(dev: &str) -> Spec {
    spec(
        "dhcp6",
        0,
        &[
            "/sbin/odhcp6c",
            "-s",
            "/sbin/a8-dhcp6",
            "-e",
            "-P",
            "0",
            "-t",
            "120",
            dev,
        ],
        vec![],
    )
}

pub struct Radio {
    pub dev: String,
    pub phy: u32,
    pub five: bool,
    /** channel for "automatic", once it has been measured */
    pub auto: Option<u32>,
    /** since when it is being measured */
    pub since: Option<std::time::Instant>,
    /** channels the kernel allows us to use */
    pub chans: Vec<u32>,
}
impl Radio {
    /// The channel to use: the chosen one, or the automatic one, or the first that is allowed.
    fn channel(&self, want: u32) -> Option<u32> {
        [want, self.auto.unwrap_or(0)]
            .into_iter()
            .find(|c| self.chans.contains(c))
            .or(self.chans.first().copied())
    }
    /// What "automatic" may choose from. Not 1 to 3: on the real A8 these are often tuned badly (docs/wifi.md).
    pub fn choices(&self) -> Vec<u32> {
        let v: Vec<u32> = self
            .chans
            .iter()
            .copied()
            .filter(|c| matches!(c, 4..=11 | 36..=48 | 149..=161))
            .collect();
        if v.is_empty() { self.chans.clone() } else { v }
    }
    /// Has the channel to be measured before this radio can start?
    pub fn measure(&self, c: &Conf, pin: Option<&str>) -> bool {
        self.auto.is_none()
            && !self.chans.is_empty()
            && c.num(if self.five {
                "wifi.chan5"
            } else {
                "wifi.chan2"
            }) == 0
            && serves(c, self.five, pin)
    }
}
/// Does this band have a network of its own?
fn serves(c: &Conf, five: bool, pin: Option<&str>) -> bool {
    if !c.on("setup.done") {
        return !five && pin.is_some();
    } // 2.4 GHz only, WPA3 only (an 8-digit PIN would not survive offline guessing with WPA2)
    if c.on("uplink.on") && five == (c.get("uplink.band") == "5") {
        return false;
    } // busy as a client
    c.on(if five { "wifi.on5" } else { "wifi.on2" }) && !c.get("wifi.key").is_empty()
}
/// hostapd set-up for one radio. SSIDs go in as hex and passwords contain no control characters,
/// so no value can add a line of its own.
pub fn hostapd(c: &Conf, r: &Radio, pin: Option<&str>, tag: &str) -> Option<Spec> {
    let ready = c.on("setup.done");
    let five = r.five;
    if !serves(c, five, pin) || r.measure(c, pin) {
        return None;
    }
    let ch = r.channel(c.num(if five { "wifi.chan5" } else { "wifi.chan2" }))?;
    let d = &r.dev;
    let mut t = format!(
        "interface={d}\nbridge=br-lan\ndriver=nl80211\nctrl_interface=/run/hostapd\nlogger_syslog=0\nlogger_syslog_level=4\nlogger_stdout=0\ncountry_code={COUNTRY}\nieee80211d=1\nieee80211n=1\nwmm_enabled=1\nmax_num_sta=40\n"
    );
    if five {
        let w = if ch >= 165 { 20 } else { c.num("wifi.width5") };
        let seg = if ch >= 149 { 155 } else { 42 };
        t += &format!(
            "hw_mode=a\nchannel={ch}\nieee80211h=1\nieee80211ac=1\nht_capab=[SHORT-GI-20]{}\n",
            if w > 20 {
                format!(
                    "[SHORT-GI-40][HT40{}]",
                    if ((ch - if ch >= 149 { 149 } else { 36 }) / 4) % 2 == 0 {
                        '+'
                    } else {
                        '-'
                    }
                )
            } else {
                String::new()
            }
        );
        // EXP7: clients may send bursts of up to 1 MB. hostapd announces only what is listed, and without it clients send bursts of 8 KB.
        t += &format!(
            "vht_capab=[RXLDPC][TX-STBC-2BY1][RX-STBC-1][MAX-A-MPDU-LEN-EXP7]{}\n",
            if w == 80 { "[SHORT-GI-80]" } else { "" }
        );
        t += &if w == 80 {
            format!("vht_oper_chwidth=1\nvht_oper_centr_freq_seg0_idx={seg}\n")
        } else {
            "vht_oper_chwidth=0\n".into()
        };
    } else {
        let w = c.num("wifi.width2");
        t += &format!(
            "hw_mode=g\nchannel={ch}\nht_capab=[SHORT-GI-20]{}\n",
            if w == 40 {
                if ch <= 7 {
                    "[SHORT-GI-40][HT40+]"
                } else {
                    "[SHORT-GI-40][HT40-]"
                }
            } else {
                ""
            }
        );
    }
    let bss = |ssid: &str, key: &str, sec: &str, hide: bool| {
        let (mgmt, pmf) = match sec {
            "wpa3" => ("SAE", 2),
            "mixed" => ("WPA-PSK SAE", 1),
            _ => ("WPA-PSK WPA-PSK-SHA256", 1),
        };
        let k = if key.len() >= 8 {
            format!("wpa_passphrase={key}\n")
        } else {
            format!("sae_password={key}\n")
        };
        format!(
            "ssid2={}\nutf8_ssid=1\nignore_broadcast_ssid={}\nauth_algs=1\nwpa=2\nwpa_key_mgmt={mgmt}\nrsn_pairwise=CCMP\nieee80211w={pmf}\nsae_pwe=2\nsae_require_mfp=1\nmulticast_to_unicast=1\n{k}",
            hexs(ssid),
            hide as u8
        )
    };
    if ready {
        let s5 = c.get("wifi.ssid5");
        t += &bss(
            if five && !s5.is_empty() {
                s5
            } else {
                c.get("wifi.ssid")
            },
            c.get("wifi.key"),
            c.get("wifi.sec"),
            c.on("wifi.hide"),
        );
        if c.on("guest.on") {
            t += &format!(
                "bss={d}-guest\nbridge=br-guest\nap_isolate=1\n{}",
                bss(
                    c.get("guest.ssid"),
                    c.get("guest.key"),
                    c.get("wifi.sec"),
                    false
                )
            )
        }
    } else {
        t += &bss(&format!("A8-setup-{tag}"), pin.unwrap_or(""), "wpa3", false)
    }
    let p = format!("/run/a8/ap-{d}.conf");
    Some(spec(
        if five { "wifi5" } else { "wifi2" },
        -100,
        &["/sbin/hostapd", &p],
        vec![f(&p, t)],
    ))
}
/// Client for the network that brings the internet. The key goes in quotes; it cannot contain a line break, and the
/// program looks for the last quote on the line, so nothing in it can end the value early.
pub fn uplink(c: &Conf, chans: &[u32], mac: &str) -> Spec {
    let mhz = chans
        .iter()
        .map(|n| (if *n > 14 { 5000 } else { 2407 } + n * 5).to_string())
        .collect::<Vec<_>>()
        .join(" ");
    let t = format!(
        "# {mac}\nctrl_interface=/run/uplink\ncountry={COUNTRY}\nsae_pwe=2\nnetwork={{\nssid={}\nscan_ssid=1\nproto=RSN\nkey_mgmt=WPA-PSK WPA-PSK-SHA256 SAE\npairwise=CCMP\ngroup=CCMP\nieee80211w=1\npsk=\"{}\"\nscan_freq={mhz}\nfreq_list={mhz}\n}}\n",
        hexs(c.get("uplink.ssid")),
        c.get("uplink.key")
    );
    spec(
        "uplink",
        -100,
        &[
            "/sbin/wpa_supplicant",
            "-D",
            "nl80211",
            "-i",
            "uplink",
            "-c",
            "/run/a8/uplink.conf",
        ],
        vec![f("/run/a8/uplink.conf", t)],
    )
}
/// `tunnel`: our address in the management tunnel. Not before it exists: dropbear does not listen on an address that comes later.
pub fn dropbear(c: &Conf, tunnel: Option<Ipv4Addr>) -> Option<Spec> {
    if !c.on("ssh.on") || !c.on("setup.done") {
        return None;
    }
    let key = conf::unb64(c.get("ssh.host")).filter(|k| !k.is_empty())?;
    let keys = c
        .list("ssh.key")
        .fold(String::new(), |s, (_, k)| s + k + "\n");
    let at = format!("{}:22", lan(c).0);
    let far = tunnel.map(|a| format!("{a}:22"));
    let mut a = vec![
        "/sbin/dropbear",
        "-F",
        "-E",
        "-s",
        "-j",
        "-T",
        "4",
        "-I",
        "1800",
        "-r",
        "/run/a8/ssh_host",
        "-D",
        "/run/ssh",
        "-p",
        &at,
    ];
    if let Some(f) = &far {
        a.extend(["-p", f])
    }
    Some(spec(
        "ssh",
        -200,
        &a,
        vec![
            f("/run/a8/ssh_host", key),
            f("/run/ssh/authorized_keys", keys),
        ],
    ))
}
pub fn web(c: &Conf) -> Spec {
    let mut files = Vec::new();
    for (k, p) in [
        ("tls.key", "/run/a8/tls.key"),
        ("tls.cert", "/run/a8/tls.crt"),
    ] {
        if let Some(b) = conf::unb64(c.get(k)).filter(|b| !b.is_empty()) {
            files.push(f(p, b))
        }
    }
    spec(
        "web",
        100,
        &[
            "/sbin/a8",
            "web",
            c.get("sys.name"),
            &lan(c).0.to_string(),
            if c.on("setup.done") { "1" } else { "0" },
        ],
        files,
    )
}
