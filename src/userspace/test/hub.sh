#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-or-later
# The hub of the management tunnel as tools/hub-add-router.sh makes it, started by wg-quick with its firewall rule: the hub
# reaches a router, a router reaches nothing. Three containers on a network without a way out: hub, router, a machine
# behind the hub. Needs WireGuard and nftables in this computer's kernel, and ./setup.sh hubtest once.
#   src/userspace/test/hub.sh
set -uo pipefail; cd "$(dirname "$0")/../../.."; I=${A8_IMAGE:-a8-build}-hub; N=a8-hub-$$; good=0 bad=0
trap 'docker rm -f $N-hub $N-router $N-inside >/dev/null 2>&1; docker network rm $N >/dev/null 2>&1' EXIT
docker network create --internal "$N" >/dev/null || exit 1
for m in hub router inside; do docker run -d --rm --name $N-$m --network "$N" --cap-add NET_ADMIN --sysctl net.ipv4.ip_forward=1 -v "$PWD/tools:/t:ro" "$I" sleep 600 >/dev/null || exit 1; done
on(){ local m=$1; shift; docker exec -i "$N-$m" sh -c "$*"; }
ip(){ docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$N-$1"; }
check(){ local n=$1; shift; if "$@"; then echo "PASS $n"; good=$((good + 1)); else echo "FAIL $n"; bad=$((bad + 1)); fi; }
no(){ ! "$@"; }
H=$(ip hub) X=$(ip inside); T=$(on hub "sh /t/hub-add-router.sh site $H:51821 'ssh-ed25519 AAAAtest' 2>/dev/null")
get(){ echo "$T" | sed -n "s/^$1 = //p" | head -1; }
check "the rule is in the hub's file" on hub "grep -q '^PostUp = nft' /etc/wireguard/a8mgmt.conf"
on hub 'wg-quick up a8mgmt' >/dev/null 2>&1; check 'wg-quick starts the hub, rule included' on hub 'nft list table inet a8mgmt >/dev/null'
# the router: everything goes into the tunnel that it wants to send there, so a refusal is the hub's doing
on router "umask 077; echo '$(get PrivateKey)' > /k; echo '$(get PresharedKey)' > /p; ip link add wg type wireguard; wg set wg private-key /k peer '$(get PublicKey)' preshared-key /p endpoint $H:51821 persistent-keepalive 1 allowed-ips 0.0.0.0/0; ip addr add $(get Address)/32 dev wg; ip link set wg up; ip route add $(get AllowedIPs) dev wg"
on inside "ip route add $(get Address) via $H"; A=$(get AllowedIPs) R=$(get Address)
serve(){ docker exec -d "$N-$1" sh -c "while :; do echo hello | nc -l -N -p 2222; done"; }; serve hub; serve router; serve inside; sleep 2
ask(){ on "$1" "nc -w 2 $2 2222 </dev/null 2>/dev/null" | grep -q hello; }
check 'the hub reaches the router' ask hub "$R"
check 'the router cannot open a connection to the hub' no ask router "$A"; check 'nor ping it' no on router "ping -c 2 -W 1 $A >/dev/null"
on router "ip route add $X/32 dev wg"; check 'nor go through it to another machine' no ask router "$X"
on hub 'nft delete table inet a8mgmt'; check 'without the rule both would work: hub' ask router "$A"; check 'without the rule both would work: machine behind it' ask router "$X"
on hub 'wg-quick down a8mgmt; wg-quick up a8mgmt' >/dev/null 2>&1; # a router that only sends keep-alives notices after two minutes, one that sends anything else after 15 seconds
for i in $(seq 15); do on router "ping -c 1 -W 1 $A >/dev/null"; ask hub "$R" && break; done
check 'after a restart of the tunnel the hub reaches the router again' ask hub "$R"; check 'and the rule is back' no ask router "$A"
on hub 'wg-quick down a8mgmt' >/dev/null 2>&1; check 'stopping the tunnel takes the rule away' no on hub 'nft list table inet a8mgmt >/dev/null 2>&1'
echo "$good of $((good + bad)) passed"; [ $bad = 0 ]
