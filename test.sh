#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-or-later
# All tests on emulated machines; no real router is touched. Needs ./setup.sh, ./setup.sh testtrees and ./build.sh first.
#   ./test.sh prepare        build what the tests need (once, and after a change)
#   ./test.sh unit | lab | image [IMAGE]      or no argument for all three. JOBS = tests at the same time (default 2)
# lab:   router, provider and clients as virtual machines. The browser test runs if ./setup.sh browser was done, the test of the
#        tunnel's server side if ./setup.sh hubtest was done.
# image: the finished file on a register model of the chip. After ./setup.sh refs also on the boot loader of an Archer C6 v4,
#        and with the first 0x25000 bytes of your own backup at stock/own-boot.bin on that of your router.
set -uo pipefail
cd "$(dirname "$0")"; U=src/userspace; L=build/userspace/lab; I=build/imagetest; J=${JOBS:-2}; mkdir -p $L $I build/regmodel
box(){ sh src/kernel/run.sh "$@"; }; export -f box
prepare(){ set -e
	(cd $U; ./dk ./build-qemu-kernel.sh; ./rk ./build.sh testbox wpas testtools; ./rk ./test/mkimages.sh)
	box gcc -O1 -shared -fPIC -o /w/build/regmodel/libmodel.so /w/src/kernel/regmodel/model_so.c
	K=/w/build/kernel-a8-test box sh /w/src/kernel/build.sh uplinktest base net pppoe wireguard sqm wifi zram crashlog regmodel wired-test; }
unit(){ (cd $U; ./rk ./test-host.sh | grep "test result" | head -1); }
lab(){
	printf '%s\n' basic guest wifi wan vpn mgmt update "low 24" "uplink main" "uplink small" "uplink guard" "uplink mute" clock "lonely nobody" "lonely visit" | (cd $U; xargs -P "$J" -I{} bash -c 'set -- $1; l=../../build/userspace/lab/$(echo "$*" | tr " " -).log; n=$1; shift; ./dk python3 -u test/$n.py "$@" > $l 2>&1; echo "$n $*: $(tail -1 $l | cut -c1-300)"' _ {})
	docker image inspect "${A8_IMAGE:-a8-build}-browser" >/dev/null 2>&1 && { (cd $U; test/dkb python3 -u test/ui.py > ../../$L/ui.log 2>&1); echo "ui: $(tail -1 $L/ui.log | cut -c1-300)"; }
	docker image inspect "${A8_IMAGE:-a8-build}-hub" >/dev/null 2>&1 && { $U/test/hub.sh > $L/hub.log 2>&1; echo "hub: $(tail -1 $L/hub.log | cut -c1-300)"; }
	(cd $U; ./dk env SLOW=,throttling.bps-write=100000 python3 -u test/slowflash.py > ../../$L/slowflash.log 2>&1); echo "slowflash: $(tail -1 $L/slowflash.log | cut -c1-300)"; }
image(){
	export IMG=/w/${1:-build/out/a8-router.bin} I
	one(){ local k=${1%%:*} c=${1#*:} l; l=$I/$k-$c.log
		case $k in model) box env DT=uplink KDIR=/w/build/out/kernel/uplinktest python3 /w/src/kernel/test/wired.py "$IMG" "$c" > "$l" 2>&1;; c6) box python3 /w/src/kernel/diag/emu_router.py "$c" "$IMG" > "$l" 2>&1;; own) box env BOOT=a8 python3 /w/src/kernel/diag/emu_router.py "$c" "$IMG" > "$l" 2>&1;; esac
		echo "$k $c: exit $?, $(grep -c ^PASS "$l") passed, $(grep -c '^FAIL' "$l") failed; $(tail -1 "$l" | cut -c1-160)"; }
	export -f one
	local t; t=$(echo model:{cable,asleep,spin,oops,up,lonely,panic,fill,flash})
	[ ! -f refs/git/c6-re/dumped_flash/flash.bin ] || t="$t $(echo c6:{start,crash,again,restart,damaged,recover})"
	[ ! -f stock/own-boot.bin ] || t="$t $(echo own:{start,crash,again,restart,damaged,recover})"
	printf '%s\n' $t | xargs -P "$J" -I{} bash -c 'one {}'; }
case "${1:-}" in "") unit; lab; image;; prepare|unit|lab|image) "$@";; *) sed -n 3,10p "$0";; esac
