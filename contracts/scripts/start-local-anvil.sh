#!/usr/bin/env bash
set -euo pipefail
if ! command -v anvil >/dev/null 2>&1; then
  echo "Foundry Anvil is required. Install Foundry first: https://getfoundry.sh/"
  exit 1
fi
echo "Starting LOCAL-ONLY EVM development node. Chain ID 31337; RPC http://127.0.0.1:8545"
echo "Never use the printed development keys or this node for real funds."
exec anvil --host 127.0.0.1 --port 8545 --chain-id 31337
