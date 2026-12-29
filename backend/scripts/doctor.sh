#!/bin/bash
# doctor — tells you what's alive and what needs attention. no fixes, just
# the truth. run it whenever something feels off.
set -u

BRAND="opencode-unlimited"
DEST="$HOME/.local/share/$BRAND"

WARP="${OUC_WARP_BIN:-}"
if [ -z "$WARP" ]; then
  if command -v warp-cli >/dev/null 2>&1; then WARP="$(command -v warp-cli)"
  elif [ -x /usr/bin/warp-cli ]; then WARP=/usr/bin/warp-cli
  elif [ -x "$HOME/.local/bin/warp-cli" ]; then WARP="$HOME/.local/bin/warp-cli"
  fi
fi
wo(){ sudo -n "$WARP" --accept-tos "$@" 2>/dev/null && return 0; sudo -n "$WARP" "$@" 2>/dev/null; }

ok(){ echo -e "  \e[32m✓\e[0m $*"; }
warn(){ echo -e "  \e[33m!\e[0m $*"; }
bad(){ echo -e "  \e[31m✗\e[0m $*"; }

echo ""
echo "  ============================="
echo "  openhop — doctor"
echo "  ============================="
echo ""

# ---- keeper (root service)
systemctl is-active ${BRAND}-keeper >/dev/null 2>&1 \
  && ok "keeper service (root)" \
  || bad "keeper down — sudo systemctl restart ${BRAND}-keeper"

# ---- warp tunnel
ST=$(wo status | head -1)
echo "$ST" | grep -q Connected \
  && ok "warp tunnel: connected" \
  || bad "warp not connected — sudo systemctl restart ${BRAND}-keeper"

# ---- kill-switch chains & egress check
IS_PROXY=0
if [ -f /etc/opencode-unlimited-vps.flag ] || [ -f "$DEST/vps.flag" ]; then
  IS_PROXY=1
elif wo settings 2>/dev/null | grep -qi "proxy"; then
  IS_PROXY=1
elif wo mode 2>/dev/null | grep -qi "proxy"; then
  IS_PROXY=1
elif ss -tln 2>/dev/null | grep -q ":40000"; then
  IS_PROXY=1
elif [ -n "${SSH_CLIENT:-}" ] || [ -n "${SSH_TTY:-}" ] || [ -n "${SSH_CONNECTION:-}" ] || [ -f /etc/cloud/cloud.cfg ] || [ -d /var/lib/cloud ]; then
  IS_PROXY=1
fi

# WARP over MASQUE can legitimately need >10s on a congested link. A single 10s shot used to
# report "tunnel down" for a tunnel that was merely slow, so retry before judging.
PROBE_TIMEOUT="${OUC_PROBE_TIMEOUT:-15}"
PROBE_TRIES="${OUC_PROBE_TRIES:-3}"
probe(){ # $1 = proxy scheme ("" = direct), $2 = url — prints the body on success
  local scheme="$1" url="$2" i out
  for i in $(seq 1 "$PROBE_TRIES"); do
    if [ -n "$scheme" ]; then
      out=$(timeout $((PROBE_TIMEOUT + 5)) curl -x "$scheme://127.0.0.1:40000" -s -m "$PROBE_TIMEOUT" "$url" 2>/dev/null || true)
    else
      out=$(timeout $((PROBE_TIMEOUT + 5)) curl -s -m "$PROBE_TIMEOUT" "$url" 2>/dev/null || true)
    fi
    [ -n "$out" ] && { printf '%s' "$out"; return 0; }
    [ "$i" -lt "$PROBE_TRIES" ] && sleep 2
  done
  return 1
}

if [ "$IS_PROXY" = "1" ]; then
  ok "isolated proxy mode active (port 40000 / SSH safe)"
  ok "kill-switch disabled in proxy mode (protects SSH connection)"
  # WireGuard can't carry proxy mode — name the real fix instead of a vague "tunnel down".
  if wo settings 2>/dev/null | grep -qi "tunnel protocol:[[:space:]]*wireguard"; then
    bad "WARP is on WireGuard — proxy mode needs MASQUE: sudo warp-cli tunnel protocol set MASQUE"
  fi
  # In isolated mode, query through proxy so we verify WARP egress without touching SSH eth0
  # the same path OpenCode uses (zen-lane.sh): WARP's port as an HTTP proxy
  CF_TRACE=$(probe http https://cloudflare.com/cdn-cgi/trace || true)
  if [ -z "$CF_TRACE" ]; then
    CF_TRACE=$(probe socks5h https://cloudflare.com/cdn-cgi/trace || true)
    [ -n "$CF_TRACE" ] && bad "WARP's port only speaks SOCKS here — OpenCode can't use it. Update cloudflare-warp."
  fi
  V6=$(echo "$CF_TRACE" | grep "^ip=" | cut -d= -f2)
  WARP_STATUS=$(echo "$CF_TRACE" | grep "^warp=" | cut -d= -f2)
  if [ -z "$V6" ]; then
    V6=$(probe socks5h https://api64.ipify.org || true)
  fi
else
  sudo -n /usr/sbin/iptables  -nL OUC_LEAKGUARD >/dev/null 2>&1 \
    && ok "kill-switch v4 installed" \
    || bad "kill-switch v4 gone — keeper reinstalls it every 45s, or restart it"
  sudo -n /usr/sbin/ip6tables -nL OUC_LEAKGUARD >/dev/null 2>&1 \
    && ok "kill-switch v6 installed" \
    || bad "kill-switch v6 gone — keeper reinstalls it every 45s, or restart it"
  CF_TRACE=$(probe "" https://cloudflare.com/cdn-cgi/trace || true)
  V6=$(echo "$CF_TRACE" | grep "^ip=" | cut -d= -f2)
  WARP_STATUS=$(echo "$CF_TRACE" | grep "^warp=" | cut -d= -f2)
  if [ -z "$V6" ]; then
    V6=$(probe "" https://api64.ipify.org || true)
  fi
fi

if [ "$WARP_STATUS" = "on" ] || [ "$WARP_STATUS" = "plus" ]; then
  ok "egress is cloudflare (warp verified): $V6"
elif [ -n "$V6" ]; then
  FIRST=$(echo "$V6" | cut -d: -f1-4)
  case "$V6" in
    2606:*|2a09:*|104.28.*|8.29.*) ok "egress is cloudflare (warp): $V6" ;;
    *) bad "egress is NOT warp ($V6) — tunnel is lying, restart keeper" ;;
  esac
else
  bad "no egress through warp — tunnel down, restart keeper"
fi

# ---- guard (user service)
systemctl --user is-active ${BRAND}-guard >/dev/null 2>&1 \
  && ok "zen-guard service (user)" \
  || bad "zen-guard down — systemctl --user start ${BRAND}-guard"

# ---- guard state
if [ -f "$DEST/guard/state.json" ]; then
  python3 - "$DEST/guard/state.json" <<'PY'
import json,sys
try:
    d=json.load(open(sys.argv[1]))
    print(f"    rotations so far: {d.get('hops',0)} · used-up /64s (until the daily reset): {len([x for x in d.get('blacklist',[]) if x])}")
except Exception as e:
    print(f"    guard state unreadable: {e}")
PY
fi

# ---- TUI shim
if [ -f "$HOME/.local/bin/opencode" ] && grep -q "zen-lane" "$HOME/.local/bin/opencode" 2>/dev/null; then
  ok "opencode entry → lane"
else
  warn "opencode entry doesn't point at the lane — reinstall or check ~/.local/bin/opencode"
fi

echo ""
echo "  all good = work. something red = run the command next to it."
echo ""
