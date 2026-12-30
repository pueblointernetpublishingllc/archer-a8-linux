# Open Linux firmware for the TP-Link Archer A8 v1.6 (MT7626)

A small router firmware for one inexpensive router: Linux 6.12 with drivers for the MediaTek MT7626 chip, including its built-in Wi-Fi, and a complete router system that fits into 4 MiB of flash and 32 MiB of memory.

**This is an experiment, not a product. Read the next section before you do anything with it.**

## Warnings

- **It can make your router unusable.** Writing firmware always can. If the boot area or the radio calibration of your unit is lost, no download brings it back.
- **It has run on one single router**: an Archer A8 v1.6, US version. Nobody has tried it on another unit, another version, the EU version, or a sibling such as the Archer C6 v4 or C80.
- **It is not from TP-Link or MediaTek**, and neither has anything to do with it. "TP-Link" and "Archer" are used only to say which device this is about. Installing it may end your warranty.
- **There is no support and no warranty of any kind.** The code is published as it is. See the licences for the full wording.
- **Security has not been reviewed by anyone independent.** Do not rely on it to protect something important.
- **United States only.** The country is fixed in the code and is not a setting. The firmware offers only the US channels 1-11, 36-48 and 149-165 and uses the power values that the factory measured for the unit. Following the radio rules is your responsibility.

## What is here, and what is not

Here: the source code, the kernel patches, the tests, and notes about the hardware.

Not here, on purpose: **finished firmware files.** Wi-Fi needs closed radio software that belongs to MediaTek and TP-Link and may not be passed on. You take it from TP-Link's own firmware download for your router, with a script from this repository. For the same reason, **do not pass on an image that you have built with Wi-Fi.**

## What works

On the real router (versions 0.3-r4 to 0.3-r13, December 2026):

| | Result |
|---|---|
| Installing through the router's own recovery page, without opening the case | works |
| Start to a usable network | about 23 seconds |
| 2.4 GHz access point, WPA3, 20 MHz | 74-82 Mbit/s from the internet, 98-112 to it, with a two-stream client |
| 5 GHz access point, 80 MHz | about 620 Mbit/s from a two-stream client to a wired computer |
| Another Wi-Fi network on 5 GHz as the internet source, a wired computer behind it | about 700 Mbit/s down, 280-540 up, depending on the time of day |
| Internet over the wired port (DHCP), a wired computer behind it | about 800 Mbit/s down, 500-600 up |
| WireGuard client with all traffic through it, WireGuard server, guest network (IPv4) | works, in short tests |
| First-time set-up over the set-up Wi-Fi: login, internet source (cable, another Wi-Fi network), own Wi-Fi, management tunnel | works, done twice from an erased state |
| Admin page, saving settings, firmware update from the page, restart after a crash | works |
| SSH from far away through the management tunnel | works, tested through one relay server |

Speeds are single measurements in one home. Yours will differ.

**Only tested in emulation, never on the real router:** PPPoE and VLAN on the wired internet port, IPv6 for the home network, and the reset button while this firmware is running.

## Known problems

- **Versions before 0.3-r8: do not use the wired internet port.** Uploads from a wired computer stopped all wired ports for good within seconds, until a restart. Fixed in patch 0059.
- **Versions before 0.3-r10: Wi-Fi stops after some minutes** when a device on one of the router's own networks uses power saving, as phones and TVs do. Both bands then send nothing until the Wi-Fi is restarted. Fixed in patch 0061, for broadcasts.
- **Versions before 0.3-r13: the same can happen when many small packets go to one sleeping device.** Since 0.3-r10 the router notices it and restarts its Wi-Fi when its internet comes over Wi-Fi. Fixed in patch 0063.
- **0.3-r13: a sleeping device with many packets waiting stops the others on its band.** They get nothing until it wakes up, for half a minute and longer. This came with patch 0063. Fixed in patch 0064.
- **Versions before 0.3-r16: encrypted name lookups could be read by an impostor if you had entered your own server with an address or a single word as its name.** The router then accepted a valid certificate of any other server. The servers offered in the list and names like `dns.example.net` were always checked. The same was true for a block list at an `https://` address without a name.
- Once, the kernel crashed right after the 2.4 GHz network had been restarted. Patch 0062 closes a gap that fits the crash report. We could not make the crash happen again, so this is not proven.
- 2.4 GHz channels 1-3 often send badly on this unit. "Automatic" does not choose them.
- Once in about 38 starts, the router's own 5 GHz network sent no broadcasts until it was switched off and on. The cause is not known.
- The speed towards a client on the router's own 5 GHz network was uneven after one start.
- No hardware acceleration: the one processor core moves every packet. That is what limits downloads.
- No radar detection, so the 5 GHz channels 52-144 are refused.
- The rest is in [docs/](docs/).

## Building and installing

[docs/building.md](docs/building.md) has the steps. In short: `./setup.sh`, put TP-Link's download at `stock/fw.zip`, `./build.sh`.

**Before the first installation, read [docs/boot.md](docs/boot.md) to the end.** It explains how to save the whole flash of your unit first, and how to get back to TP-Link's firmware.

## Contents

| | |
|---|---|
| `src/kernel/` | 63 patches for Linux 6.12.123, configurations, diagnostic image, tests |
| `src/boot/` | boot stub, the tool that packs an image, tests with a virtual router |
| `src/userspace/` | the router system: program `a8` (Rust), web page, build scripts, test lab |
| `src/wifi/` | script that takes the radio software out of TP-Link's download, radio stand-in for tests |
| `docs/` | [building](docs/building.md), [boot and recovery](docs/boot.md), [hardware](docs/hardware.md), [kernel](docs/kernel.md), [Wi-Fi](docs/wifi.md), [router system](docs/userspace.md) |

## How this was made

Most of the code and the documentation in this repository was written by an AI model (Claude, by Anthropic) at the direction of Pueblo Internet Publishing LLC. Mistakes are possible, also in the notes.

The radio driver builds on Linux's own `mt7615` driver. What was missing was learned from published GPL code, from the Archer C80 port by Castish, and from reverse engineering TP-Link's released firmware for this router. That means: parts of its machine code were disassembled and read, and some parts were run in an emulator to see what they send to the radio.

The purpose was to make Linux work with this hardware. What was taken from it are facts: register addresses, the order of steps, and the layout and values of the messages that the radio understands. Comments in the radio driver mark such facts as VENDOR. TP-Link's firmware itself is not in this repository, and neither is a disassembly of it. Some tests run it on your computer, from the copy that you download yourself. MediaTek's confidential Wi-Fi source code was not opened or used.

## Licence and credits

- Kernel patches: GPL-2.0-only, the parts for `mt76` ISC, as marked in each file.
- Boot stub and kernel tools: GPL-2.0-only.
- Router program and user space scripts: GPL-2.0-or-later. The finished program is linked with wolfSSL (GPL-3.0), so a build of it is under GPL-3.0.
- Radio tools and tests in `src/wifi/`: ISC.

A line at the top of each file says which one applies. Where a file cannot carry such a line, the licence of its folder above applies. The texts are in [LICENSES/](LICENSES/). Other people's work and its authors are listed in [CREDITS.md](CREDITS.md).

© 2026 Pueblo Internet Publishing LLC. Portions of this project were generated with AI. Copyright is claimed in the human-authored material and in the selection and arrangement of the whole.
