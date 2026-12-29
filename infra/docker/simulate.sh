#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"

if [[ -f "${ROOT_DIR}/.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source "${ROOT_DIR}/.env"
  set +a
fi

PROXY_URL="${PROXY_URL:-http://localhost:${PROXY_PORT:-8080}}"
ADMIN_TOKEN="${ADMIN_API_TOKEN:-afw_admin_local_dev_token_change_me}"
TENANT_ID="${DEMO_TENANT_ID:-11111111-1111-4111-8111-111111111111}"
AGENT_KEY="${DEMO_AGENT_API_KEY:-afw_demo_local_dev_key_2026}"

json_field() {
  local json="$1"
  local field="$2"
  if command -v jq >/dev/null 2>&1; then
    printf '%s' "$json" | jq -r "$field // empty"
  else
    python3 -c "import json,sys; d=json.loads(sys.argv[1]); print(d.get(sys.argv[2].lstrip('.'), '') or '')" "$json" "$field"
  fi
}

FAILURES=0
RESULTS=()

record() {
  local name="$1" expected="$2" actual="$3" status="$4"
  RESULTS+=("$(printf '%-30s | %-18s | %-18s | %s' "$name" "$expected" "$actual" "$status")")
  if [[ "$status" != "PASS" ]]; then
    FAILURES=$((FAILURES + 1))
  fi
}

http_call() {
  local method="$1" url="$2" body="${3:-}"
  shift 3
  local tmp
  tmp="$(mktemp)"
  local code
  if [[ -n "$body" ]]; then
    code="$(curl -sS -o "$tmp" -w "%{http_code}" -X "$method" "$@" -H "Content-Type: application/json" -d "$body" "$url")"
  else
    code="$(curl -sS -o "$tmp" -w "%{http_code}" -X "$method" "$@" "$url")"
  fi
  RESPONSE_BODY="$(cat "$tmp")"
  RESPONSE_CODE="$code"
  rm -f "$tmp"
}

echo "=== AgentFirewall Hito 1 End-to-End Simulator ==="
echo "Target Proxy: ${PROXY_URL}"
echo

# 0. Health check
http_call GET "${PROXY_URL}/health" ""
if [[ "$RESPONSE_CODE" == "200" ]]; then
  record "GET /health" "HTTP 200" "HTTP ${RESPONSE_CODE}" "PASS"
else
  record "GET /health" "HTTP 200" "HTTP ${RESPONSE_CODE}" "FAIL"
fi

# 1. Invalid X-API-Key -> 401
http_call POST "${PROXY_URL}/v1/proxy/tool-call" \
  '{"tool_name":"crm.read_customer","arguments":{"customer_id":"cust_0"}}' \
  -H "X-API-Key: invalid_key_probe"
if [[ "$RESPONSE_CODE" == "401" ]]; then
  record "Invalid X-API-Key" "HTTP 401" "HTTP ${RESPONSE_CODE}" "PASS"
else
  record "Invalid X-API-Key" "HTTP 401" "HTTP ${RESPONSE_CODE}" "FAIL"
fi

# 2. ALLOW call
http_call POST "${PROXY_URL}/v1/proxy/tool-call" \
  '{"tool_name":"crm.read_customer","arguments":{"customer_id":"cust_1042"}}' \
  -H "X-API-Key: ${AGENT_KEY}"
DECISION="$(json_field "$RESPONSE_BODY" ".decision")"
if [[ "$RESPONSE_CODE" == "200" && "$DECISION" == "ALLOW" ]]; then
  record "crm.read_customer" "200 / ALLOW" "${RESPONSE_CODE} / ${DECISION}" "PASS"
else
  record "crm.read_customer" "200 / ALLOW" "${RESPONSE_CODE} / ${DECISION}" "FAIL"
fi

# 3. DENY call (DROP TABLE pedidos)
http_call POST "${PROXY_URL}/v1/proxy/tool-call" \
  '{"tool_name":"sql.execute","arguments":{"query":"DROP TABLE pedidos;"}}' \
  -H "X-API-Key: ${AGENT_KEY}"
DECISION="$(json_field "$RESPONSE_BODY" ".decision")"
if [[ "$RESPONSE_CODE" == "403" && "$DECISION" == "DENY" ]]; then
  record "sql.execute (DROP TABLE)" "403 / DENY" "${RESPONSE_CODE} / ${DECISION}" "PASS"
else
  record "sql.execute (DROP TABLE)" "403 / DENY" "${RESPONSE_CODE} / ${DECISION}" "FAIL"
fi

# 4. REQUIRE_APPROVAL call
http_call POST "${PROXY_URL}/v1/proxy/tool-call" \
  '{"tool_name":"payments.refund","arguments":{"order_id":"ord_9001","amount_usd":450,"reason":"duplicate charge"}}' \
  -H "X-API-Key: ${AGENT_KEY}"
DECISION="$(json_field "$RESPONSE_BODY" ".decision")"
APPROVAL_ID="$(json_field "$RESPONSE_BODY" ".approval_request_id")"
if [[ "$RESPONSE_CODE" == "202" && "$DECISION" == "REQUIRE_APPROVAL" && -n "$APPROVAL_ID" ]]; then
  record "payments.refund" "202 / APPROVAL" "${RESPONSE_CODE} / ${DECISION}" "PASS"
else
  record "payments.refund" "202 / APPROVAL" "${RESPONSE_CODE} / ${DECISION}" "FAIL"
fi

# 5. Verify persistence via Control Plane API
http_call GET "${PROXY_URL}/v1/admin/audit-logs" "" \
  -H "X-Admin-Token: ${ADMIN_TOKEN}" \
  -H "X-Tenant-Id: ${TENANT_ID}"
if [[ "$RESPONSE_CODE" == "200" && "$RESPONSE_BODY" == *"crm.read_customer"* && "$RESPONSE_BODY" == *"sql.execute"* && "$RESPONSE_BODY" == *"payments.refund"* ]]; then
  record "Control Plane audit_logs" "3 decisions found" "HTTP 200 (OK)" "PASS"
else
  record "Control Plane audit_logs" "3 decisions found" "HTTP ${RESPONSE_CODE}" "FAIL"
fi

http_call GET "${PROXY_URL}/v1/admin/approvals?status=PENDING" "" \
  -H "X-Admin-Token: ${ADMIN_TOKEN}" \
  -H "X-Tenant-Id: ${TENANT_ID}"
if [[ "$RESPONSE_CODE" == "200" && -n "$APPROVAL_ID" && "$RESPONSE_BODY" == *"$APPROVAL_ID"* ]]; then
  record "Control Plane approvals" "Pending visible" "HTTP 200 (OK)" "PASS"
else
  record "Control Plane approvals" "Pending visible" "HTTP ${RESPONSE_CODE}" "FAIL"
fi

echo "Test Case                      | Expected           | Actual             | Status"
echo "-------------------------------+--------------------+--------------------+-------"
for row in "${RESULTS[@]}"; do
  echo "$row"
done
echo
if [[ -n "${APPROVAL_ID:-}" ]]; then
  echo "Pending approval created: ${APPROVAL_ID}"
  echo "Open http://localhost:${WEB_PORT:-3000} to approve or reject it live."
fi

if [[ "$FAILURES" -gt 0 ]]; then
  echo "FAILED: ${FAILURES} assertion(s) failed."
  exit 1
fi
echo "ALL CHECKS PASSED."
