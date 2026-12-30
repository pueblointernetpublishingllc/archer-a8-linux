# Building

You need Linux on a 64-bit PC, Docker, `curl`, `git`, and about 10 GB of disk space. Everything is compiled inside a container; nothing is installed on your computer. All fetched files are checked against SHA-256 values stored here.

## 1. Set up, once

    ./setup.sh

This makes the container and fetches the Linux source, the user space programs and the Rust toolchain into `build/`.

## 2. TP-Link's own firmware file

The Wi-Fi chip needs radio software that belongs to MediaTek and TP-Link. This repository does not contain it.

1. Download the firmware for **Archer A8 V1, US, version 1.13.15 Build 240812** from TP-Link's support page for the router.
2. Save the zip, unchanged, as `stock/fw.zip`.

The build takes six files out of it and checks each one. Another version is refused. Without this file you get an image without Wi-Fi.

Keep this file. It is also the way back to TP-Link's firmware.

**Do not publish or pass on** `stock/`, or any image built with it.

## 3. Build

    ./build.sh diag     # diagnostic image: reads out your flash, cannot write it
    ./build.sh          # the router firmware

Results in `build/out/`:

| File | What it is |
|---|---|
| `a8-diag-page-first.bin` | for the first installation: offers a full copy of your flash |
| `a8-router.bin` | the router firmware |

Then read [boot.md](boot.md) before installing anything.

`./build.sh kernel`, `stub`, `userspace` and `pack` repeat single steps. `A8_VERSION=...` sets the version shown on the page.

## Signing your own updates (optional)

    src/userspace/sign.py newkey my-key.pem        # prints the public half
    mkdir -p build/userspace/keys
    # put the printed line into build/userspace/keys/update.pub, then build

Without a key every update counts as unsigned, and the page asks you to confirm it.

## Tests

None of these touch a real router.

    ./setup.sh testtrees        # register model of the chip
    ./setup.sh browser hubtest refs   # optional: browser test, server side of the management tunnel, boot loader of an Archer C6 v4
    ./test.sh prepare
    ./test.sh                   # or: ./test.sh unit | lab | image

| | What it runs |
|---|---|
| `unit` | tests of the router program, with damaged and random input |
| `lab` | router, internet provider and clients as virtual machines |
| `image` | the finished file on a register model of the chip, and with a real boot loader in an emulator |

Two tests use a timer and can fail on a busy computer; repeat those alone. If you put the first 0x25000 bytes of your own backup at `stock/own-boot.bin`, the image test also uses the boot loader of your router.

Two parts are not in `test.sh`: the older tests of the boot chain (`src/boot/tests/`) and those of the radio driver (`src/wifi/tests/`, see [wifi.md](wifi.md)). The head of each file says how to run it.
