#!/usr/bin/env bash
set -euo pipefail
RPC_URL="${NRM_LOCAL_RPC_URL:-http://127.0.0.1:8545}"
if [[ -z "${ANVIL_PRIVATE_KEY:-}" ]]; then
  echo "Set ANVIL_PRIVATE_KEY to a throwaway key printed by your local Anvil instance."
  echo "Never use a real wallet private key or seed phrase."
  exit 1
fi
if ! command -v forge >/dev/null 2>&1; then
  echo "Foundry Forge is required."
  exit 1
fi
cd "$(dirname "$0")/.."
forge create src/NRMAssetFactory.sol:NRMAssetFactory \
  --rpc-url "$RPC_URL" \
  --private-key "$ANVIL_PRIVATE_KEY" \
  --broadcast
