#!/bin/sh
# SPDX-License-Identifier: ISC
# Builds the User Mode Linux kernel with our driver, and the radio stand-in.
# Runs inside the build container. Needs build/wifi-a8/linux = 6.12.123 with
# src/wifi/patches applied, and in build/wifi-a8/fwroot the files
# mediatek/mt7626_*.bin (tools/extract-wifi-blobs.py) and regulatory.db.
set -e
O=/w/build/wifi-a8/um
S=/w/src/wifi/tests/sim
export ARCH=um HOME=/tmp
cd /w/build/wifi-a8/linux
[ -f $O/.config ] || make -s O=$O allnoconfig KCONFIG_ALLCONFIG=$S/sim.config
make -s -j3 O=$O vmlinux modules
mkdir -p $O/sim
cp $S/* $O/sim/
make -s O=$O M=$O/sim W=1 modules
