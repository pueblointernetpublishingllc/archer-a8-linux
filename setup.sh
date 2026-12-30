#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Run once. Makes the build container and fetches everything that is not part of this repository into build/:
# Linux 6.12.123, the user space sources, the Rust toolchain. Needs Docker, about 10 GB of disk, x86-64.
#   ./setup.sh [step...]     steps: image sources rust kernel (default: all) | testtrees browser hubtest refs (only for the tests)
set -euo pipefail
cd "$(dirname "$0")"; R=$PWD; I=${A8_IMAGE:-a8-build}; mkdir -p build/dl build/out build/boot build/diag build/userspace/dl build/rust stock
KV=6.12.123; KSHA=392e4f76ff9c70efabf4dc6d35ed340934b8b8c58e1c02fe8e19c53d842d37d5
RUST=1.101.0; RUSTUP=1.29.4; RUSTUP_SHA=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
in_box(){ docker run --rm --cpus "${CPUS:-3}" --memory 1800m ${NETOFF:+--network none} -u "$(id -u):$(id -g)" -e HOME=/tmp \
	-e RUSTUP_HOME=/w/build/rust/rustup -e CARGO_HOME=/w/build/rust/cargo -v "$R:/w" -w /w "$I" "$@"; }
get(){ # sha256 file url: from there, or from a mirror; the checksum decides
	[ -f "$2" ] && echo "$1  $2" | sha256sum -c --quiet 2>/dev/null && return
	local u n; n=$(basename "$2")
	for u in "$3" "https://sources.openwrt.org/$n" "https://sources.buildroot.net/${n%%-[0-9]*}/$n"; do
		echo "fetching $u"
		curl -fL --connect-timeout 15 --speed-limit 1000 --speed-time 30 --retry 1 -sS -o "$2.part" "$u" && echo "$1  $2.part" | sha256sum -c --quiet && mv "$2.part" "$2" && return
	done
	echo "could not fetch $n"; return 1; }
tree(){ # directory [step]: a working tree of the kernel; it gets its name only when it is complete
	[ -d "build/$1" ] && return; rm -rf "build/$1.part"
	NETOFF=1 in_box git clone -q --shared /w/build/linux "/w/build/$1.part"; [ $# -lt 2 ] || "$2" "build/$1.part"; mv "build/$1.part" "build/$1"; }
patched(){ NETOFF=1 in_box sh -c 'cd /w/'"$1"' && git -c user.name=a8 -c user.email=a8@localhost -c commit.gpgsign=false am -q /w/src/kernel/patches/*.patch'; }
modelled(){ patched "$1"; NETOFF=1 in_box git -C "/w/$1" apply /w/src/kernel/patches-test/0001-regmodel-test-only.patch; }
image(){ docker build -t "$I" docker; }
browser(){ docker build -t "$I-browser" --build-arg "BASE=$I" -f docker/Dockerfile.browser docker; }
hubtest(){ docker build -t "$I-hub" -f docker/Dockerfile.hub docker; }
sources(){
	local p=(); get $KSHA build/dl/linux-$KV.tar.xz "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$KV.tar.xz" & p+=($!)
	while read -r sha file url _; do get "$sha" "build/userspace/dl/$file" "$url" & p+=($!); done < <(grep '^[0-9a-f]\{64\} ' src/userspace/sources.sha256)
	local i; for i in "${p[@]}"; do wait "$i"; done
	mkdir -p build/userspace/regdb; tar xf build/userspace/dl/wireless-regdb-*.tar.xz -C build/userspace/regdb --strip-components=1; }
rust(){
	get $RUSTUP_SHA build/rust/rustup-init "https://static.rust-lang.org/rustup/archive/$RUSTUP/x86_64-unknown-linux-gnu/rustup-init"; chmod +x build/rust/rustup-init
	in_box build/rust/rustup-init -y -q --no-modify-path --profile minimal --default-toolchain $RUST -c rust-src
	# the standard library is compiled from source for this chip; these are the crates it needs
	in_box sh -c 'cargo=/w/build/rust/cargo/bin; RUSTC_BOOTSTRAP=1 PATH=$cargo:$PATH cargo fetch --locked --manifest-path "$($cargo/rustc --print sysroot)/lib/rustlib/src/rust/library/Cargo.toml"'; }
kernel(){
	if [ ! -d build/linux/.git ]; then rm -rf build/linux build/linux.part; mkdir build/linux.part; tar xf build/dl/linux-$KV.tar.xz -C build/linux.part --strip-components=1
		NETOFF=1 in_box sh -c "cd build/linux.part && git init -q && git add -A -f && git -c user.name=a8 -c user.email=a8@localhost commit -q -m 'linux $KV'"; mv build/linux.part build/linux; fi
	tree kernel-a8 patched; tree userspace/linux-qemu; }
testtrees(){ # register model of the chip, and the plain kernel for the boot stub
	tree kernel-a8-test modelled; tree kernel-boot-qemu; }
refs(){ # other people's repositories that some tests read; nothing from them ends up in the firmware
	one(){ [ -d "refs/git/$1" ] || { mkdir -p "refs/git/$1"; git -C "refs/git/$1" init -q; git -C "refs/git/$1" fetch -q --depth 1 "$2" "$3"; git -C "refs/git/$1" checkout -q FETCH_HEAD; }; }
	one uboot-c88 https://github.com/a-andre/u-boot_mt7626_archer_c88 d989f455e75b97d3563f07c18b51c8b7c1b6c7d0
	one c6-re https://github.com/hacefresko/TP-Link-Archer-C6-EU-re 30d379a2b9b2113347151ff3cfa7e120a5b098e1; }
[ $# -gt 0 ] || set -- image sources rust kernel
for s; do case $s in image|sources|rust|kernel|testtrees|browser|hubtest|refs) echo "=== $s"; $s;; *) echo "unknown step: $s"; exit 1;; esac; done
echo "done"
