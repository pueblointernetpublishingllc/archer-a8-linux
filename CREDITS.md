# Credits

## Included in this repository

| What | Author | Licence |
|---|---|---|
| Patch 0015 in `src/kernel/patches/`: MT7626 bring-up code of the Archer C80 port, https://github.com/Castish/openwrt , commit `1e2660e7` | **Castish** | GPL-2.0-only |
| Patches 0001-0014: Realtek switch driver and switch tag, taken from newer Linux versions | Alvin Šipraga, Luiz Angelo Daros de Luca, Mieczyslaw Nalewaj, Johan Alvarado; full sign-off lines in each patch | GPL-2.0 |
| Patch 0016: MT7629 clock | Chuanhong Guo | GPL-2.0 |
| All other kernel patches change files of the Linux kernel, most of all the `mt76` Wi-Fi driver by Felix Fietkau, Lorenzo Bianconi, Ryder Lee, Sean Wang and others | see the files in the kernel | GPL-2.0, `mt76`: ISC |
| `src/userspace/patches/busybox/` | Ariadne Conill, Kyle Steere, Sanghyun Park, Radoslav Kolev; as carried by Alpine Linux | GPL-2.0 |
| `src/userspace/patches/dnsmasq/0000-underflow.patch` | Doran Moppert; from Fedora | GPL-2.0 or GPL-3.0 |
| `src/userspace/patches/musl/`, except the two files `a8-*` | Rich Felker, Szabolcs Nagy | MIT |

**The C80 port by Castish deserves special mention.** It was the first open code known to us that ran Ethernet and Wi-Fi on this chip. Many facts about the start of the radio and the network chip came from it.

## Fetched while building, not included

| Component | Licence |
|---|---|
| Linux 6.12.123 | GPL-2.0 |
| busybox 1.38.0 | GPL-2.0 |
| dnsmasq 2.93 | GPL-2.0 or GPL-3.0 |
| hostapd and wpa_supplicant 2.12.2 | BSD-3-Clause |
| dropbear 2026.95 | MIT and similar |
| wolfSSL 5.9.6 | GPL-3.0 |
| Monocypher 4.0.3 | BSD-2-Clause or CC0 |
| musl 1.2.6 | MIT |
| ppp 2.5.5 | BSD-style, some parts GPL-2.0 or LGPL |
| odhcp6c | GPL-2.0 |
| libnl-tiny | LGPL-2.1 |
| wireless-regdb 2026.09.03 | ISC |
| Rust 1.101.0 standard library | MIT or Apache-2.0 |
| WireGuard tools (tests only) | GPL-2.0 |

Addresses and checksums: `src/userspace/sources.sha256` and `setup.sh`.

## Read, not copied

- TP-Link's GPL release of U-Boot for a sibling, https://github.com/a-andre/u-boot_mt7626_archer_c88 : flash layout, image format, switch registers. One test compiles files from it; `setup.sh refs` fetches them.
- https://github.com/hacefresko/TP-Link-Archer-C6-EU-re : notes and a flash dump of an Archer C6 v4, used by the virtual router in the tests.
- https://github.com/issacnetero/router-firmware-research and https://github.com/skchdf/tplink-rac1950g-notes : boot logs and notes about siblings.

## Not included, and not ours to give

The radio software of the MT7626 belongs to MediaTek and TP-Link. See [docs/building.md](docs/building.md).
