# Wi-Fi

The radio of the MT7626 runs with Linux's own `mt76` driver, module `mt7615`, and patches 0034-0036, 0042-0044, 0047, 0049, 0053, 0058 and 0061-0064. On the real router both bands work at the same time, as access point (WPA3 on 2.4 GHz) and as client of another network (WPA2 on 5 GHz).

Comments in the code say how each fact is known: PROVEN, VENDOR (from TP-Link's released firmware: read in its disassembled machine code, or seen while running parts of it in an emulator), or INFERRED.

## Compared with the chips that mt76 already knows

| Topic | MT7626 |
|---|---|
| Register blocks | as MT7663, except ARB at 0x23000. A fixed table instead of a remap window |
| Second band | own register window, 0x82080000 -> 0x40000 |
| Chip id | 0x8a00 at 0x18002000 and 0x18002004, connectivity id 0x10040101 |
| Data queues | as MT7622: data 0, 1, 2, 4; firmware 3; management 5; commands 15; two receive rings |
| Scheduler, transmit descriptors, station table | as MT7663 |
| Interrupt | SPI 211, level low |
| Start | the boot loader has switched the power on. The host loads four files into the first 2 MiB of memory (0x0, 0x43000, 0x75000, 0x146800), releases the radio's processor and waits for 0x1d1e at 0x18002600 |
| Taking ownership | needs 10 ms or more after that mark |
| Patch and main firmware | same container as MT7663, patch address 0x1c000. Commands go over ring 15 also during the download |
| Transmit reports | a version field selects entries of 2 or 4 bytes |
| Calibration | MT7663 style, 1 KiB at the start of the last flash sector, id 0x7626 |

## Things that were hard to find

**A client joins, but no data passes.** The firmware leaves the normal queues of every new station entry switched off (0x82060260, one bit per entry) and paused (0x82060360). Frames are taken from the ring and never sent. Only management frames get through. The driver must clear both bits after adding a station.

**After some minutes nothing is sent any more, on both bands.** As soon as one station sleeps, the firmware pauses the table entry that sends to everybody (0x8206036c, entries 126 and 127), and does not open it after the beacon. The broadcasts pile up in the chip. When they have used all 512 packet numbers, which both bands share, sending stops for good, while receiving goes on. With one broadcast or two per second that takes 5 to 7 minutes. The driver now opens the entries again ten times a second (patch 0061). Sleeping stations would then miss broadcasts, because the firmware marks waiting broadcasts in the wrong beacon. So hostapd sends IPv4, IPv6 and ARP broadcasts to each station by itself (`multicast_to_unicast=1`); those wait for a sleeping station as they should.

**The same happens with packets for one sleeping station.** The chip keeps them, and mac80211 limits them by airtime only: a small packet counts as a few microseconds, so more than a thousand may wait. With 10 small packets per second to one sleeping computer, sending stopped on both bands within a minute (6.12.113 and 6.12.123). Since patch 0063, no client of the router's own networks may hold more packet numbers than are still free. The same test with 0.3-r13, 5 minutes: no ping lost, and after two minutes of sleep the computer still got its packets.

**That limit had two faults of its own in 0.3-r13.** With two sleeping connections, 10 small packets per second to each, a phone on the same band got nothing for 15 to 60 seconds at a time, awake or asleep. The air was free, the phone's own packets came in, and the other band went on. The reason: a station at its limit went back to the head of the send list of mac80211, was found there again, and ended the round before anybody else had a turn. Patch 0064 puts it at the end. The other fault: eight sleeping devices together left only 2 packet numbers. Now a client that has taken no packet for 100 ms may hold only a quarter of the free ones, which leaves 84. (A quarter for everybody, sleeping or not, cost an awake client half its download speed: 36 instead of 70 Mbit/s.) With 0.3-r16 the phone answered 564 of 570 pings in the same test, at 10 to 40 packets per second.

Those two minutes were the fault of the computer's own card, a MediaTek MT7922 with power saving on: it received the beacons that announced its packets and did not fetch them, on another router too. A phone (Galaxy S9) in deep sleep answers within 0.3 s in the median and 4.4 s at most, about the same as on another router. If a Linux computer with this card is hard to reach, `iw dev NAME set power_save off` helps.

**The short guard interval** is ignored when it is only set in the station command. The driver writes the bits into the station table together with the rates.

**The channel power table has no effect** on the air. What works is extended command 0x58: format 1 switches it on, format 2 lowers the power by 0, 1, 3, 6, 9 or 12 dB. It is only in test images, so the router always sends with the calibrated power.

**Announce the burst size.** hostapd tells clients only what is listed in `vht_capab`. Without `[MAX-A-MPDU-LEN-EXP7]` they send bursts of 8 KB, and 5 GHz uploads to the router fall from about 620 to 430 Mbit/s.

**The first 2 MiB of memory belong to the radio.** The kernel must not be placed there.

## What the driver refuses

- To start if power, chip id, reset or DMA are not in a known state. The log names the register.
- To start without valid calibration data of this unit.
- To use more power than calibrated.
- 5 GHz channels that need radar detection.

If the radio firmware stops answering, both Wi-Fi interfaces go away and the wired side carries on. If the start of the radio takes the whole router down, the next start leaves it off, and the page offers to try again.

## Known problems

- **2.4 GHz channels 1-3:** about every second or third time they are set, the router sends badly until the next change (35-40 Mbit/s, about half of the frames lost). The cause is open. "Automatic" chooses only from 4-11.
- **No broadcasts on the router's own 5 GHz network**, seen once in about 38 starts. Switching the network off and on helped. Not reproduced.
- As a client under steady full load, many frames need a second try. How much of this is the router and how much the air is not known.
- 40 MHz on 2.4 GHz falls back to 20 MHz when neighbours are heard, as the standard demands.
- Noise measurement and sensitivity tuning are switched off, because the format of those commands is unknown. Range may suffer.

## Memory

2 MiB are reserved for the radio firmware. Buffers take about 3.5 MiB idle and up to about 8 MiB busy (calculated). The rings are smaller than usual for this reason; the kernel's own default for queued frames alone would be 16 MiB for each band.

## The radio files

`src/wifi/tools/extract-wifi-blobs.py stock.zip OUTDIR` takes six files out of TP-Link's download and checks each one. `./build.sh` calls it. They are not redistributable.

## Tests

`src/wifi/tests/sim/` runs the driver in User Mode Linux against a stand-in for the radio: firmware download, both bands, stations, keys, data, and provoked failures (`faults.sh`). The stand-in was written from the same knowledge as the driver, so it shows that the driver is consistent, not that the real radio agrees.

It needs in `build/wifi-a8/`: a kernel tree with the patches (`linux`), and the radio files and `regulatory.db` (`fwroot`).

`compare.py` and `stock-extra.py` compare our commands with those that TP-Link's code builds. They need the trace scripts and traces from the research folder of the C80 port, and TP-Link's file. All 39 frames of the firmware download were identical.
