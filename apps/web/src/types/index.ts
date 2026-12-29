export type PolicyAction = "ALLOW" | "DENY" | "REQUIRE_APPROVAL";
export type ApprovalStatus = "PENDING" | "APPROVED" | "REJECTED";
export type AuditDecision = "ALLOW" | "DENY" | "REQUIRE_APPROVAL" | "RATE_LIMITED";

export interface Tenant {
  id: string;
  name: string;
  plan: string;
  created_at: string;
}

export interface AgentKeyView {
  id: string;
  tenant_id: string;
  agent_name: string;
  key_prefix: string;
  rate_limit_rpm: number;
  is_active: boolean;
  created_at: string;
}

export interface Policy {
  id: string;
  tenant_id: string;
  name: string;
  tool_pattern: string;
  action: PolicyAction;
  conditions_json: Record<string, unknown>;
  priority: number;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface PolicyPayload {
  name: string;
  tool_pattern: string;
  action: PolicyAction;
  conditions_json: Record<string, unknown>;
  priority: number;
  is_active: boolean;
}

export interface ApprovalRequestView {
  id: string;
  tenant_id: string;
  agent_id: string;
  agent_name: string;
  tool_name: string;
  payload_json: Record<string, unknown>;
  reason: string;
  status: ApprovalStatus;
  decided_by: string | null;
  decided_at: string | null;
  expires_at: string;
  created_at: string;
}

export interface AuditLogView {
  id: string;
  tenant_id: string;
  agent_id: string;
  agent_name: string;
  tool_name: string;
  decision: AuditDecision;
  reason: string;
  latency_ms: number;
  created_at: string;
}

export interface HealthStatus {
  status: string;
  service: string;
  database: string;
}
