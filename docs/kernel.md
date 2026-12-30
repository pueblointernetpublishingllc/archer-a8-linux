# The kernel

Linux 6.12.123 with 63 patches in `src/kernel/patches/`, applied in order. 6.12 is a longterm version, supported until December 2028. Number 0046 is missing: that fix is in 6.12.123.

`setup.sh` does not touch kernel trees that are already there. To change to another kernel version, move `build/linux`, `build/kernel-*` and `build/userspace/linux-qemu` away first.

| Patches | What | From |
|---|---|---|
| 0001-0014 | Realtek switch driver: bridging, VLAN, address tables, 2.5G link | newer Linux versions |
| 0015 | bring-up code of the Archer C80 port. The router kernel does not use its drivers; the diagnostic image can fall back to them | Castish |
| 0016 | MT7629 clock fix | Chuanhong Guo |
| 0017-0033 | MT7626 for clocks, pins, power, watchdog, flash, Ethernet; device trees | this project |
| 0034-0036 | the radio, see [wifi.md](wifi.md) | this project |
| 0037-0050 | port separation, crash log, fixes from running on the real router | this project |
| 0051-0058 | speed | this project |
| 0059-0060 | a stopped Ethernet transmitter; restart after a crash | this project |
| 0061-0063 | Wi-Fi that stops when a device sleeps (0061, 0063); a half-received burst after a network restart (0062) | this project |
| 0064 | One device that may not send held up all others on its band | this project |

The MT7626 is a close relative of the MT7629, which Linux knows. Most drivers needed little more than a new name. The hard parts were starting the Ethernet side from cold, and the radio.

## 0. No floating-point unit

The MT7626 has none. A single floating-point instruction ends the program; if that program is `init`, the kernel panics. This caused the first failed start on the real router. Now the kernel is built without support for it, the emulators run without it, and `src/userspace/checkfp.sh` stops the build if any program contains such an instruction.

## Starting Ethernet from cold

TP-Link's factory loader starts our file without setting up the network. Linux therefore does all of it: power domain, clocks, switch reset, switch settings and the 2.5G link.

Things that cost time:

- The PLL clocks have a 20 MHz parent. If it is missing in the device tree, every clock reads 0 Hz and the flash driver divides by zero.
- The Ethernet power domain driver is not built without `CONFIG_PM`.
- The network driver must not look for MediaTek's switch tag; this switch uses Realtek's.
- Mainline's table for the nine 2.4 GHz radio pins of the MT7629 had only eight modes. The ninth was read past the end of the array. Fixed in 6.12.123.
- The switch joins all ports after a reset. The first thing the driver does is to separate them.
- A normal restart turned the watchdog off. A driver that hung then left the router dead until the plug was pulled.
- **Do not read the switch's `registers` file under `/sys/kernel/debug/regmap/`.** It stops the wired ports until the next restart.

The A8's second U-Boot was run in an emulator to record the order of its register writes (`src/kernel/regmodel/`). The diagnostic image can replay that recording if the normal way fails.

## Size

The kernel with Wi-Fi is about 1.8 MB compressed. What some features cost, each from a full build with one change (`src/kernel/matrix.sh`):

| Feature | Flash, KiB | Memory, KiB |
|---|---|---|
| Wi-Fi in total | 275 | 517 |
| IPv6 | 107 | 232 |
| nftables, NAT and connection tracking | 93 | 184 |
| WireGuard | 32 | 78 |
| CAKE and shaping | 28 | 62 |
| zram swap | 23 | 45 |
| bridge multicast snooping | 19 | 41 |
| bridge VLAN filtering | 12 | 26 |
| PPPoE | 9 | 21 |
| flowtable | 9 | 15 |

LZMA instead of XZ costs 118 KiB of flash. ARM instead of Thumb-2 code saves 45 KiB of flash and costs 1.2 MB of memory.

## Forwarding speed

Measured on the real router: internet over 5 GHz Wi-Fi, out to one computer on a gigabit port, downloads with 4 to 8 connections.

| Change | Mbit/s |
|---|---|
| before | 300 |
| the radio writes Ethernet headers itself, which also gives hardware checksums; forwarded packets merged into lists; Ethernet driver accepts packets in pieces | 478 |
| packet path compiled with -O2 (`A8_FAST_PATH`), normal SLUB instead of SLUB_TINY | about 530 |
| fewer slow reads of descriptors | about 545 |
| one queue per switch port, limited to 970 Mbit/s | about 710 |

The last step was real loss: the processor feeds the switch at 2.5 Gbit/s, and 7 % of the packets were dropped in front of a 1 Gbit/s port.

For the other direction: the switch tag now sits behind the packet, so the hardware can check the checksums, and Ethernet is polled in a thread. Before that, Ethernet starved the radio under full load, and 5 to 50 Mbit/s were left.

Memory is slow: 140-230 ns for each cache miss. A TCP packet costs about 20,000 cycles. At full load the processor is the limit.

**Wired internet port**, 0.3-r8, 3 to 5 connections with one wired computer: 757-801 Mbit/s down, 504-608 up. Both ways at once: 747-759 down and 409-502 up.

**A mistake of ours, in versions before 0.3-r8:** one of the "fewer slow reads" took the transmit descriptors for a row. They are one only until the hardware gives them back in another order, which happens as soon as two switch ports are busy. Traffic from a home port to the wired internet port then stopped the transmitter within seconds. The driver saw the timeout, found none of its error bits set, and did nothing. Patch 0059 follows the links in the descriptors again, and resets the engine after every timeout.

### Hardware acceleration

The chip has an engine for it (PPE), and TP-Link's firmware uses it for the wired ports. Linux can only use it with a MediaTek switch. Here it would need a different way of marking packets (ordinary VLAN tags), and changes in the offload code. Nobody has started on that. It would not help Wi-Fi.

## Configurations

`src/kernel/build.sh NAME fragment...` builds one kernel from the pieces in `src/kernel/config/` and reports every option that did not take effect. The router uses `base net pppoe wireguard sqm wifi zram crashlog speed`. The fragment `wifidebug` adds debugging files; do not use it in an image for daily use.

| Device tree | For |
|---|---|
| `...-daily` | the router firmware |
| `...-uplink`, `...-wired` | the same with test limits, and without Wi-Fi |
| `...-backup`, `...-diag` | diagnostic image |
| `...-inherit` | takes over a link that U-Boot has started |

## Tests

`src/kernel/patches-test/` adds a model of the chip's registers and of the flash chip to the emulated machine. It shows what the software writes, not how the hardware reacts. With it, `src/kernel/test/wired.py` runs a finished image: start, first set-up, saving, a complete firmware update at the real speed of the flash chip, crashes, and a radio driver that hangs.
