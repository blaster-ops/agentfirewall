-- Idempotent development seed for AgentFirewall (Hito 1 MVP).
-- IMPORTANT: No plaintext API keys are stored here or in PostgreSQL.
-- `key_hash` is the SHA-256 hex digest of DEMO_AGENT_API_KEY from `.env.example`.

INSERT INTO tenants (id, name, plan)
VALUES (
    '11111111-1111-4111-8111-111111111111',
    'Acme AI Labs (Demo)',
    'pro'
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO api_keys (id, tenant_id, agent_name, key_hash, key_prefix, rate_limit_rpm, is_active)
VALUES (
    '22222222-2222-4222-8222-222222222222',
    '11111111-1111-4111-8111-111111111111',
    'support-mcp-agent',
    'cc545ad76419c3c90d3fb12b9410d20674672b0803aac62990d7e69d86e4c940',
    'afw_demo_',
    60,
    TRUE
)
ON CONFLICT (id) DO NOTHING;

-- Lower priority integer = evaluated first.
INSERT INTO policies (id, tenant_id, name, tool_pattern, action, conditions_json, priority, is_active)
VALUES
    (
        '33333333-3333-4333-8333-333333333301',
        '11111111-1111-4111-8111-111111111111',
        'Block Destructive SQL & .env Secrets',
        '*',
        'DENY',
        '{"builtin_guardrails": true}'::jsonb,
        10,
        TRUE
    ),
    (
        '33333333-3333-4333-8333-333333333302',
        '11111111-1111-4111-8111-111111111111',
        'Require Approval for Payment Operations',
        'payments.*',
        'REQUIRE_APPROVAL',
        '{"description": "Financial mutations require human-in-the-loop sign-off"}'::jsonb,
        20,
        TRUE
    ),
    (
        '33333333-3333-4333-8333-333333333303',
        '11111111-1111-4111-8111-111111111111',
        'Allow Read-Only CRM Lookups',
        'crm.read_*',
        'ALLOW',
        '{}'::jsonb,
        50,
        TRUE
    )
ON CONFLICT (id) DO NOTHING;
