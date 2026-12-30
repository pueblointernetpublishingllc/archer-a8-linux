# The router system

One program of our own, `a8`, does most of the work: it is `init`, supervises the other programs, sets up network and firewall, serves the web page, and forwards name lookups over an encrypted connection. It is written in Rust without third-party packages. `unsafe` code is confined to system calls and the link to the crypto libraries (`sys.rs`, `tls.rs`).

Around it: busybox, dnsmasq, hostapd, wpa_supplicant, dropbear, pppd, odhcp6c, musl, and wolfSSL.

**No cloud, no telemetry, no UPnP.**

## Functions

| Function | On the real router | In the test lab |
|---|---|---|
| Home network, DHCP, local names | works | tested |
| Internet over another Wi-Fi network | works | tested |
| Wi-Fi access point, automatic channel | works | tested, simulated radios |
| Admin page over HTTP and HTTPS | works | tested, also in Chromium |
| Settings kept in flash | works | tested, with 16 power cuts while saving |
| Firmware update from the page | works | tested, with power cuts |
| Front lights | work | tested |
| Internet by cable: DHCP | works | tested |
| Internet by cable: fixed address, PPPoE, VLAN | not tested | tested |
| IPv6 | the router itself: works; prefix for the home network: not tested | tested |
| Guest network | works, short test on 2.4 GHz | tested with a wired stand-in |
| WireGuard server with QR code, WireGuard client | works, short test with IPv4 | tested against the reference tools |
| Port forwards, traffic shaping | start; no traffic tested | tested |
| Block lists, encrypted lookups with certificate check | not measured separately | tested with 60,000 names |
| SSH, keys only, off by default | works | tested |
| Management tunnel for SSH from far away | works | tested |
| Reset button held for 10 seconds | not tested | not tested |

## First start

1. The router is at `http://192.168.77.1`. It gives out addresses but does **not** share the internet yet.
2. Wi-Fi is one 2.4 GHz network with WPA3. Its password is the PIN on the label of your unit. Without a readable PIN, Wi-Fi stays off.
3. One page asks for everything. Every other command is refused until then.
   - User name and password for the admin page. The password needs at least 10 characters.
   - Where the internet comes from: a cable (automatic, PPPoE or a fixed address) or another Wi-Fi network with its name and password.
   - Name and password of your own Wi-Fi.
   - Optional: the management tunnel, as a text to paste and, if it moved, the server's address. See "Looking after a router from far away".
4. All of it is saved in one step, or nothing. A device on the set-up Wi-Fi then has to join your new network.
5. Only then is forwarding switched on. If the firewall cannot be loaded, forwarding stays off.

## Internet over another Wi-Fi network

Internet page, "Source". One band joins the other network (5 GHz unless changed), the other band carries your own. The home range is 192.168.77.0/24, so that it does not clash with the usual 192.168.0.x and 192.168.1.x of the router in front.

If the connection stands but the other router no longer answers at all, not even with its hardware address, the Wi-Fi programs are restarted after 30 seconds and again after 2 minutes. After 5 minutes the whole router restarts, once, and only if the internet has worked since the last start. After that the Wi-Fi is restarted every half hour. An internet failure behind a router that still answers restarts nothing. The lab checks this (`test/uplink.py mute`). There is no such watch when the internet comes in over the cable.

## Everything through a VPN

VPN page, "All traffic, and stop it if the VPN is down". While it is on:

- The home network, guests and devices connected to the router's own WireGuard server reach the internet only through the VPN. If it is down, they reach nothing. The firewall also cuts connections that were open before.
- Name lookups go through the VPN too. If your internet provider is chosen for lookups, the name server from the VPN configuration is used instead, or Quad9 if it names none.
- Port forwards from the internet do not work.

Outside the VPN stay: the tunnel itself, the management tunnel (if it is on), the lookup of the VPN server's own name, setting the clock, and the router's DHCP or PPPoE exchange with your provider.

The rules are set before any other program starts, and they stay in place while settings change. The lab checks this by watching the wire (`test/vpn.py`). It was also checked on the real router with IPv4, including a restart with the VPN on.

## Looking after a router from far away

A router at another place usually has no address that can be reached from outside. With the management tunnel it calls a server of yours, a hub, and SSH comes back through that. It works behind other routers, too.

- The tunnel is a WireGuard interface of its own, separate from the VPN page. It carries no traffic of the home network, and the hub cannot reach devices there.
- Only SSH and ping from the hub's one address are let in. The admin page is not.
- It needs SSH with at least one key. While it is on, SSH cannot be switched off.
- `mgmt.host` must be an address with a port, not a name, so that it also works when lookups do not.
- "All traffic through the VPN" does not stop it.

The easy way: run [tools/hub-add-router.sh](../tools/hub-add-router.sh) as root on the hub. It makes the keys, adds the router to the hub's WireGuard interface and prints a text. Paste that text on the router's set-up page, or later on the System page under "Management from far away". There you can also change the server's address alone, switch the tunnel off, and see whether it is connected. The text contains the router's private key, so delete it afterwards.

```
hub-add-router.sh cabin 192.0.2.1:51821 "ssh-ed25519 AAAA..."
```

The first call also puts a firewall rule into that file (it needs `nft`): nothing can be opened from the tunnel, neither to the hub nor through it. Without it, somebody who takes the router and reads the keys from its flash could reach every service of the hub that listens on all addresses. For a hub made before this, the script prints the two lines to add.

To remove a router, delete its `[Peer]` part from `/etc/wireguard/a8mgmt.conf` and restart `wg-quick@a8mgmt`.

By hand, over the API or on the router, in one step:

```
a8 set '{"ssh.on":"1", "ssh.key.0":"ssh-ed25519 ...", "mgmt.on":"1", "mgmt.key":"<private key of the router>", "mgmt.ip":"10.0.9.2",
  "mgmt.hub":"10.0.9.1", "mgmt.peer":"<public key of the hub>", "mgmt.psk":"<shared key, optional>", "mgmt.host":"192.0.2.1:51821"}'
```

On the hub, WireGuard needs `10.0.9.1/32` as its own address, and the router's public key with `AllowedIPs = 10.0.9.2/32`.

New firmware, from the hub's side. The file is checked as on the page; `unsigned` is only needed for a file that is not signed with your update key:

```
ssh root@10.0.9.2 "a8 update $(stat -c %s FILE.bin) unsigned" < FILE.bin
```

**The clock matters.** WireGuard refuses a handshake that is dated before the last one it has seen, and the router has no clock that runs without power. So it saves the time once a day and before every planned restart, whether a time server has answered or not, and goes on from there. After a power cut the tunnel may stay down until a time server has answered, or at most for about a day if none can be reached. A step of more than 10 minutes needs two time servers that agree, one of them on the internet; if only one ever answers, its time is used after 5 to 7 minutes.

If the tunnel stays down although the router has internet, the hub may have seen a handshake with a date in the future. Restart the interface on the hub, then it forgets that date:

```
systemctl restart wg-quick@a8mgmt
```

What it cannot do: help when the place has no internet, or when a bad firmware is installed. There is one place for the firmware in flash, so somebody then has to upload a good file on the recovery page.

## Password guessing

After 5 wrong passwords an address has to wait, 30 seconds at first and up to 15 minutes. After 20 wrong ones from all addresses together, only one more attempt a minute is allowed.

The second limit does not apply to an address that has logged in since the router was started, nor in an open session, where updates, a new password and the factory reset ask for the password again. There only the limit for the address itself counts. So once you have logged in, nobody can keep you out by guessing from other addresses.

One gap is left: right after a restart no address is known yet. Somebody who keeps guessing at that moment can keep your first login waiting. Their address is in the log, and switching their device off ends it.

## Lights

| Light | Meaning |
|---|---|
| Power | blinks while starting or writing firmware, then steady |
| 2.4 GHz | own network is on the air |
| 5 GHz | joined, or own network on the air; slow blink while trying |
| LAN | a port has a link |
| Internet | green: something on the internet answers. Orange: connected, but nothing answers. Off: no connection |

## Settings

One text file, in two copies in the 88 KiB settings area, each with a number and a checksum. The older one is overwritten, and the newer one stays until the write has been read back. If both are damaged, the router starts as new, with sharing off.

## Updates

- Accepted only if product, lengths and checksum are right. A file that carries a boot loader is refused.
- The program can only open the firmware area for this. Boot loader, MAC address and calibration are out of its reach.
- A file signed with your own key (Ed25519) is shown as signed. An unsigned one needs an explicit "I trust this file". That also keeps the way back to TP-Link's firmware open.
- The first block is written last. If the power fails in between, the factory loader sees a bad image and opens its recovery page.
- The file is held in memory while it is checked. If too little is free, the page says so and asks for a restart first.

## Memory

About 20 MB are usable after the kernel. On the real router 12-14 MB stayed free with both bands busy. In the lab, with a guest network, WireGuard, shaping, a 60,000-name block list, downloads and 9,000 half-open connections at once, 2.6 MB stayed free and nothing was killed.

`vm.watermark_boost_factor=0` is needed on such a small machine. Without it the kernel held back 4 MB after a fragmented allocation and killed programs during an update.

## Left out

Dynamic DNS, statistics for each device, scheduled Wi-Fi, WPS, mesh, DNSSEC checking on the router, a package system, languages other than English, updates that install themselves.

## Files

| | |
|---|---|
| `build.sh` | builds everything; run it as `./rk ./build.sh [step...]` |
| `a8/` | the program |
| `www/` | the page |
| `configs/`, `patches/` | for the other programs |
| `mkrootfs.sh`, `checkfp.sh`, `sizes.sh` | root file system, check for floating-point code, size table |
| `sign.py` | update key and signatures |
| `test/` | the lab: virtual machines joined by local sockets, without any outside network |
