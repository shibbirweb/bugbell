#!/usr/bin/env bash
# Starts `bugbell mcp` as a client does, over pipes, and checks that it lists its tools.
#
# Usage: .github/scripts/smoke-mcp.sh <path to the bugbell binary>
set -euo pipefail

requests='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}'

answers="$({ printf '%s\n' "$requests"; sleep 5; } | "$1" mcp)"
for tool_name in list_issues get_issue check_now get_prompt list_templates set_status; do
  if ! grep -q "\"$tool_name\"" <<< "$answers"; then
    echo "::error::bugbell mcp did not list $tool_name: $answers"
    exit 1
  fi
done
echo "bugbell mcp answered and listed its tools."
