import type {
  AgentKeyView,
  ApprovalRequestView,
  AuditLogView,
  HealthStatus,
  Policy,
  PolicyPayload,
  Tenant,
} from "../types";

export interface ApiAuthContext {
  adminToken: string;
  tenantId: string;
}

class ApiError extends Error {
  status: number;
  code?: string;

  constructor(message: string, status: number, code?: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
  }
}

async function request<T>(
  path: string,
  options: RequestInit = {},
  auth?: Partial<ApiAuthContext>
): Promise<T> {
  const headers = new Headers(options.headers);
  if (!headers.has("Content-Type") && options.body) {
    headers.set("Content-Type", "application/json");
  }
  if (auth?.adminToken) {
    headers.set("X-Admin-Token", auth.adminToken);
  }
  if (auth?.tenantId) {
    headers.set("X-Tenant-Id", auth.tenantId);
  }

  const res = await fetch(path, { ...options, headers });
  if (!res.ok) {
    let message = `HTTP ${res.status}`;
    let code: string | undefined;
    try {
      const payload = (await res.json()) as { error?: string; code?: string };
      if (payload.error) message = payload.error;
      code = payload.code;
    } catch {
      // Ignore non-JSON error body.
    }
    throw new ApiError(message, res.status, code);
  }

  return (await res.json()) as T;
}

export const api = {
  health: () => request<HealthStatus>("/health"),

  listTenants: (adminToken: string) =>
    request<Tenant[]>("/v1/admin/tenants", {}, { adminToken }),

  listAgents: (auth: ApiAuthContext) =>
    request<AgentKeyView[]>("/v1/admin/agents", {}, auth),

  listPolicies: (auth: ApiAuthContext) =>
    request<Policy[]>("/v1/admin/policies", {}, auth),

  createPolicy: (auth: ApiAuthContext, payload: PolicyPayload) =>
    request<Policy>(
      "/v1/admin/policies",
      {
        method: "POST",
        body: JSON.stringify(payload),
      },
      auth
    ),

  updatePolicy: (
    auth: ApiAuthContext,
    policyId: string,
    payload: Partial<PolicyPayload>
  ) =>
    request<Policy>(
      `/v1/admin/policies/${policyId}`,
      {
        method: "PUT",
        body: JSON.stringify(payload),
      },
      auth
    ),

  deletePolicy: (auth: ApiAuthContext, policyId: string) =>
    request<{ deleted: boolean; id: string }>(
      `/v1/admin/policies/${policyId}`,
      { method: "DELETE" },
      auth
    ),

  listAuditLogs: (
    auth: ApiAuthContext,
    filters?: { decision?: string; tool?: string }
  ) => {
    const params = new URLSearchParams();
    if (filters?.decision && filters.decision !== "ALL") {
      params.set("decision", filters.decision);
    }
    if (filters?.tool?.trim()) {
      params.set("tool", filters.tool.trim());
    }
    const qs = params.toString();
    return request<AuditLogView[]>(
      `/v1/admin/audit-logs${qs ? `?${qs}` : ""}`,
      {},
      auth
    );
  },

  listApprovals: (auth: ApiAuthContext, status?: string) => {
    const params = new URLSearchParams();
    if (status && status !== "ALL") {
      params.set("status", status);
    }
    const qs = params.toString();
    return request<ApprovalRequestView[]>(
      `/v1/admin/approvals${qs ? `?${qs}` : ""}`,
      {},
      auth
    );
  },

  approveRequest: (auth: ApiAuthContext, approvalId: string, decidedBy: string) =>
    request<ApprovalRequestView>(
      `/v1/admin/approvals/${approvalId}/approve`,
      {
        method: "POST",
        body: JSON.stringify({ decided_by: decidedBy }),
      },
      auth
    ),

  rejectRequest: (auth: ApiAuthContext, approvalId: string, decidedBy: string) =>
    request<ApprovalRequestView>(
      `/v1/admin/approvals/${approvalId}/reject`,
      {
        method: "POST",
        body: JSON.stringify({ decided_by: decidedBy }),
      },
      auth
    ),
};

export function formatTimestamp(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("es-MX", {
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export function formatExpiry(iso: string): string {
  const diffMs = new Date(iso).getTime() - Date.now();
  if (diffMs <= 0) return "Expirada";
  const totalSec = Math.floor(diffMs / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return mins > 0 ? `Expira en ${mins}m ${secs}s` : `Expira en ${secs}s`;
}
