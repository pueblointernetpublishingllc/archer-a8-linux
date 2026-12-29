#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-or-later
# Run as root on your server (the "hub"): makes the management tunnel for one more router and prints the text to paste into
# the router's set-up page (or System page, "Management from far away").
#   hub-add-router.sh NAME SERVER_ADDRESS:PORT "ssh-ed25519 AAAA..."
# NAME: letters, digits and dashes. SERVER_ADDRESS: the public IP address of this server, not a name. The SSH key: the public
# key of the person who will log in. The first call also makes the hub itself (WireGuard interface a8mgmt, network 10.0.9.x).
# Other values: IF=interface NET=10.0.9 before the command. Needs wireguard-tools, and nftables for the next point.
# A new hub gets a rule of its own: nothing may be opened from the tunnel, neither to this server nor through it. So somebody
# who takes a router and reads its keys gets no further. Your other firewall rules are left alone.
# The text holds the router's private key: pass it on safely and delete it after the set-up.
set -eu; umask 077
IF=${IF:-a8mgmt}; NET=${NET:-10.0.9}; DIR=${DIR:-/etc/wireguard}; C=$DIR/$IF.conf
die(){ echo "$*" >&2; exit 1; }
[ $# = 3 ] || { sed -n '3,10s/^# \{0,1\}//p' "$0" >&2; exit 1; }
name=$1 host=$2 ssh=$3
case $name in ''|-*|*[!A-Za-z0-9-]*) die "the name may only have letters, digits and dashes";; esac
case $host in *:*) ;; *) die "give the server as address:port";; esac
port=${host##*:}; case $port in ''|*[!0-9]*) die "give the server as address:port";; esac
case ${host%:*} in \[*:*\]) ;; ''|*[!0-9.]*) die "the server must be an IP address, not a name";; esac
case $ssh in "ssh-ed25519 AAAA"*|"ssh-rsa AAAA"*|"ecdsa-sha2-nistp"*" AAAA"*) ;; *) die "that is not an SSH public key";; esac
[ "$(printf %s "$ssh" | wc -l)" = 0 ] || die "one SSH key, please"
wg --version >/dev/null 2>&1 || die "wireguard-tools is missing"
rule='PostUp = nft '"'"'table inet %i { chain in { type filter hook input priority -5; iifname "%i" ct state != { established, related } drop; }; chain through { type filter hook forward priority -5; iifname "%i" drop; }; }'"'"'
PostDown = nft delete table inet %i'
warn(){ printf '%s\n' "WARNING: $1" "A stolen router could then reach what this server offers. Put these two lines below [Interface] in $C and restart wg-quick@$IF:" "$rule" >&2; }
if [ ! -f "$C" ]; then
	mkdir -p "$DIR"; printf '[Interface]\nAddress = %s.1/32\nListenPort = %s\nPrivateKey = %s\nMTU = 1280\n' "$NET" "$port" "$(wg genkey)" > "$C"
	if command -v nft >/dev/null 2>&1; then printf '%s\n' "$rule" >> "$C"; else warn "nft (package nftables) is missing, so nothing closes the tunnel towards this server."; fi
	echo "made $C" >&2
elif ! grep -q '^PostUp' "$C"; then warn "$C has no rule that closes the tunnel towards this server."; fi
val(){ sed -n "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*//p" "$C" | head -n 1; }
hub=$(val Address); hub=${hub%%/*}; hub=${hub%%,*}; NET=${hub%.*}
[ "$(val ListenPort)" = "$port" ] || echo "note: this server listens on port $(val ListenPort), the text says $port" >&2
! grep -qx "# $name" "$C" || die "$name is already in $C"
n=2; while [ "$NET.$n" = "$hub" ] || grep -qF "$NET.$n/32" "$C"; do n=$((n + 1)); [ $n -lt 255 ] || die "no address left"; done
key=$(wg genkey); pub=$(echo "$key" | wg pubkey); psk=$(wg genpsk); me=$(val PrivateKey | wg pubkey)
printf '[Peer]\n# %s\nPublicKey = %s\nPresharedKey = %s\nAllowedIPs = %s/32\n' "$name" "$pub" "$psk" "$NET.$n" >> "$C"
if ip link show "$IF" >/dev/null 2>&1; then
	t=$C.tmp; echo "$psk" > "$t"; wg set "$IF" peer "$pub" preshared-key "$t" allowed-ips "$NET.$n/32"; rm -f "$t"; ip route replace "$NET.$n/32" dev "$IF"
else echo "now start it: systemctl enable --now wg-quick@$IF, and let UDP port $port through the firewall" >&2; fi
echo "$name: log in with ssh root@$NET.$n on this server" >&2
printf '[Interface]\nPrivateKey = %s\nAddress = %s\n# SSHKey = %s\n[Peer]\nPublicKey = %s\nPresharedKey = %s\nEndpoint = %s\nAllowedIPs = %s\n' "$key" "$NET.$n" "$ssh" "$me" "$psk" "$host" "$hub"
