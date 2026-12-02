#!/usr/bin/env bash
# Downloads the discovery of every built-in network from the VPN API and overwrites
# crates/nym-vpn-network-config/default/<network>_discovery.json.
#
# Usage: update-default-discovery.sh

set -euo pipefail

cd "$(dirname "$0")/../crates/nym-vpn-network-config/default"
for network in mainnet sandbox canary; do
    curl -fsS -o "${network}_discovery.json.tmp" "https://nymvpn.com/api/public/v1/.wellknown/$network/discovery.json"
    mv "${network}_discovery.json.tmp" "${network}_discovery.json"
done
