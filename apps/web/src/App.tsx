import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  Bot,
  CheckCircle2,
  ClipboardCheck,
  KeyRound,
  RefreshCw,
  Shield,
  ShieldAlert,
} from "lucide-react";
import { api } from "./lib/api";
import type {
  AgentKeyView,
  ApprovalRequestView,
  AuditLogView,
  HealthStatus,
  Policy,
  PolicyPayload,
  Tenant,
} from "./types";
import { ApprovalsQueue } from "./components/ApprovalsQueue";
import { AuditTimeline } from "./components/AuditTimeline";
import { PoliciesView } from "./components/PoliciesView";
import { AgentsView } from "./components/AgentsView";

type TabId = "approvals" | "audit" | "policies" | "agents";

const STORAGE_TOKEN_KEY = "afw_admin_token";

export default function App() {
  const [activeTab, setActiveTab] = useState<TabId>("approvals");
  const [adminToken, setAdminToken] = useState<string>(
    () =>
      localStorage.getItem(STORAGE_TOKEN_KEY) ||
      import.meta.env.VITE_DEMO_ADMIN_TOKEN ||
      ""
  );
  const [tokenDraft, setTokenDraft] = useState(adminToken);
  const [showTokenModal, setShowTokenModal] = useState(false);

  const [health, setHealth] = useState<HealthStatus | null>(null);
  const [tenants, setTenants] = useState<Tenant[]>([]);
  const [selectedTenantId, setSelectedTenantId] = useState<string>("");

  const [agents, setAgents] = useState<AgentKeyView[]>([]);
  const [policies, setPolicies] = useState<Policy[]>([]);
  const [auditLogs, setAuditLogs] = useState<AuditLogView[]>([]);
  const [approvals, setApprovals] = useState<ApprovalRequestView[]>([]);

  const [decisionFilter, setDecisionFilter] = useState("ALL");
  const [toolQuery, setToolQuery] = useState("");
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const activeTenant = useMemo(
    () => tenants.find((t) => t.id === selectedTenantId) ?? null,
    [tenants, selectedTenantId]
  );

  const fetchHealthAndTenants = useCallback(async () => {
    try {
      const h = await api.health();
      setHealth(h);
    } catch {
      setHealth(null);
    }

    if (!adminToken.trim()) {
      setError(
        "Configura tu Admin Token (X-Admin-Token) para conectar con el Control Plane."
      );
      return;
    }

    try {
      const list = await api.listTenants(adminToken);
      setTenants(list);
      setError(null);
      setSelectedTenantId((prev) => {
        if (prev && list.some((t) => t.id === prev)) return prev;
        return list[0]?.id ?? "";
      });
    } catch (err) {
      setError(
        err instanceof Error
          ? `No se pudo autenticar contra el Control Plane: ${err.message}`
          : "Error al conectar con el Control Plane."
      );
    }
  }, [adminToken]);

  const fetchTenantData = useCallback(async () => {
    if (!adminToken.trim() || !selectedTenantId) return;
    const auth = { adminToken, tenantId: selectedTenantId };
    setLoading(true);
    try {
      const [agentList, policyList, logList, approvalList] = await Promise.all([
        api.listAgents(auth),
        api.listPolicies(auth),
        api.listAuditLogs(auth, { decision: decisionFilter, tool: toolQuery }),
        api.listApprovals(auth, "ALL"),
      ]);
      setAgents(agentList);
      setPolicies(policyList);
      setAuditLogs(logList);
      setApprovals(approvalList);
      setError(null);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Error cargando datos del tenant."
      );
    } finally {
      setLoading(false);
    }
  }, [adminToken, selectedTenantId, decisionFilter, toolQuery]);

  useEffect(() => {
    void fetchHealthAndTenants();
  }, [fetchHealthAndTenants]);

  useEffect(() => {
    void fetchTenantData();
  }, [fetchTenantData]);

  useEffect(() => {
    if (!autoRefresh || !adminToken.trim() || !selectedTenantId) return;
    const timer = window.setInterval(() => {
      void fetchTenantData();
    }, 5000);
    return () => window.clearInterval(timer);
  }, [autoRefresh, adminToken, selectedTenantId, fetchTenantData]);

  const kpis = useMemo(() => {
    const allowed = auditLogs.filter((l) => l.decision === "ALLOW").length;
    const denied = auditLogs.filter(
      (l) => l.decision === "DENY" || l.decision === "RATE_LIMITED"
    ).length;
    const pending = approvals.filter((a) => a.status === "PENDING").length;
    return { total: auditLogs.length, allowed, denied, pending };
  }, [auditLogs, approvals]);

  const handleSaveToken = () => {
    const trimmed = tokenDraft.trim();
    localStorage.setItem(STORAGE_TOKEN_KEY, trimmed);
    setAdminToken(trimmed);
    setShowTokenModal(false);
  };

  const authCtx = { adminToken, tenantId: selectedTenantId };

  const navItems: { id: TabId; label: string; icon: typeof Shield; badge?: number }[] = [
    {
      id: "approvals",
      label: "Aprobaciones",
      icon: ClipboardCheck,
      badge: kpis.pending || undefined,
    },
    { id: "audit", label: "Auditoría", icon: Activity },
    { id: "policies", label: "Políticas", icon: Shield },
    { id: "agents", label: "Agentes", icon: Bot },
  ];

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900 lg:flex">
      <aside className="border-b border-slate-200 bg-white lg:flex lg:w-64 lg:shrink-0 lg:flex-col lg:border-b-0 lg:border-r">
        <div className="flex items-center gap-2.5 border-b border-slate-200 px-5 py-4">
          <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-teal-700 text-white">
            <Shield className="h-5 w-5" />
          </div>
          <div>
            <p className="text-sm font-bold tracking-tight text-slate-900">
              AgentFirewall
            </p>
            <p className="text-[11px] font-medium text-slate-500">
              Control Plane · Hito 1
            </p>
          </div>
        </div>

        <nav className="flex gap-1 overflow-x-auto p-3 lg:flex-1 lg:flex-col">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                id={`nav-${item.id}`}
                onClick={() => setActiveTab(item.id)}
                className={`flex shrink-0 items-center justify-between gap-2 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                  active
                    ? "bg-teal-50 text-teal-800"
                    : "text-slate-600 hover:bg-slate-100 hover:text-slate-900"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <Icon className="h-4 w-4" />
                  {item.label}
                </span>
                {item.badge !== undefined && (
                  <span className="rounded-full bg-amber-100 px-2 py-0.5 text-[11px] font-semibold text-amber-800">
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>

        <div className="hidden border-t border-slate-200 p-4 text-xs text-slate-500 lg:block">
          <div className="flex items-center gap-2">
            <span
              className={`h-2 w-2 rounded-full ${
                health?.status === "ok" ? "bg-emerald-500" : "bg-rose-500"
              }`}
            />
            <span>
              Proxy:{" "}
              <strong className="font-medium text-slate-700">
                {health?.status === "ok" ? "Saludable" : "Sin conexión"}
              </strong>
            </span>
          </div>
          <p className="mt-1 text-[11px] text-slate-400">
            Open-Core · Apache-2.0
          </p>
        </div>
      </aside>

      <div className="min-w-0 flex-1">
        <header className="border-b border-slate-200 bg-white px-5 py-4 lg:px-8">
          <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
            <div>
              <h1 className="text-xl font-semibold tracking-tight text-slate-900">
                Consola de Seguridad MCP
              </h1>
              <p className="text-xs text-slate-500">
                Aislamiento multi-tenant, motor determinista y aprobaciones en vivo.
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {tenants.length > 0 && (
                <select
                  id="tenant-selector"
                  aria-label="Seleccionar tenant"
                  value={selectedTenantId}
                  onChange={(e) => setSelectedTenantId(e.target.value)}
                  className="rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-800 focus:border-teal-600 focus:outline-none"
                >
                  {tenants.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.name} ({t.plan})
                    </option>
                  ))}
                </select>
              )}

              <button
                type="button"
                id="btn-token-config"
                onClick={() => {
                  setTokenDraft(adminToken);
                  setShowTokenModal(true);
                }}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
              >
                <KeyRound className="h-3.5 w-3.5 text-teal-700" />
                Token Admin
              </button>

              <button
                type="button"
                onClick={() => setAutoRefresh((v) => !v)}
                className={`inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium ${
                  autoRefresh
                    ? "border-teal-200 bg-teal-50 text-teal-800"
                    : "border-slate-300 bg-white text-slate-600"
                }`}
              >
                Auto 5s: {autoRefresh ? "ON" : "OFF"}
              </button>

              <button
                type="button"
                id="btn-refresh"
                onClick={() => void fetchTenantData()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`}
                />
                Actualizar
              </button>
            </div>
          </div>
        </header>

        <main className="mx-auto max-w-7xl space-y-6 p-5 lg:p-8">
          {error && (
            <div className="flex items-start gap-2.5 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-800">
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          <div className="grid grid-cols-2 gap-4 xl:grid-cols-4">
            <div className="afw-card px-4 py-3.5">
              <p className="text-xs font-medium text-slate-500">
                Llamadas registradas
              </p>
              <p className="mt-1 text-2xl font-semibold tracking-tight text-slate-900">
                {kpis.total}
              </p>
            </div>
            <div className="afw-card px-4 py-3.5">
              <p className="flex items-center gap-1.5 text-xs font-medium text-slate-500">
                <CheckCircle2 className="h-3.5 w-3.5 text-emerald-600" />
                Permitidas (ALLOW)
              </p>
              <p className="mt-1 text-2xl font-semibold tracking-tight text-emerald-700">
                {kpis.allowed}
              </p>
            </div>
            <div className="afw-card px-4 py-3.5">
              <p className="flex items-center gap-1.5 text-xs font-medium text-slate-500">
                <ShieldAlert className="h-3.5 w-3.5 text-rose-600" />
                Bloqueadas (DENY)
              </p>
              <p className="mt-1 text-2xl font-semibold tracking-tight text-rose-700">
                {kpis.denied}
              </p>
            </div>
            <div className="afw-card px-4 py-3.5">
              <p className="text-xs font-medium text-slate-500">
                Aprobaciones pendientes
              </p>
              <p className="mt-1 text-2xl font-semibold tracking-tight text-amber-700">
                {kpis.pending}
              </p>
            </div>
          </div>

          {activeTab === "approvals" && (
            <ApprovalsQueue
              approvals={approvals}
              loading={loading}
              onApprove={async (id) => {
                await api.approveRequest(authCtx, id, "admin-console");
                await fetchTenantData();
              }}
              onReject={async (id) => {
                await api.rejectRequest(authCtx, id, "admin-console");
                await fetchTenantData();
              }}
            />
          )}

          {activeTab === "audit" && (
            <AuditTimeline
              logs={auditLogs}
              loading={loading}
              decisionFilter={decisionFilter}
              toolQuery={toolQuery}
              onDecisionFilterChange={setDecisionFilter}
              onToolQueryChange={setToolQuery}
            />
          )}

          {activeTab === "policies" && (
            <PoliciesView
              policies={policies}
              loading={loading}
              onCreate={async (payload: PolicyPayload) => {
                await api.createPolicy(authCtx, payload);
                await fetchTenantData();
              }}
              onUpdate={async (id: string, payload: Partial<PolicyPayload>) => {
                await api.updatePolicy(authCtx, id, payload);
                await fetchTenantData();
              }}
              onDelete={async (id: string) => {
                await api.deletePolicy(authCtx, id);
                await fetchTenantData();
              }}
            />
          )}

          {activeTab === "agents" && (
            <AgentsView
              agents={agents}
              tenant={activeTenant}
              loading={loading}
            />
          )}
        </main>
      </div>

      {showTokenModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4 backdrop-blur-[1px]">
          <div className="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-xl">
            <h2 className="text-base font-semibold text-slate-900">
              Configurar X-Admin-Token
            </h2>
            <p className="mt-1 text-xs text-slate-500">
              Token del Control Plane (variable <code className="rounded bg-slate-100 px-1 py-0.5">ADMIN_API_TOKEN</code> en <code className="rounded bg-slate-100 px-1 py-0.5">.env</code>). En el Hito 2 se reemplazará por login JWT/OAuth.
            </p>
            <input
              id="admin-token-input"
              type="password"
              value={tokenDraft}
              onChange={(e) => setTokenDraft(e.target.value)}
              className="mt-3 w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-xs focus:border-teal-600 focus:outline-none focus:ring-2 focus:ring-teal-600/20"
            />
            <div className="mt-4 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setShowTokenModal(false)}
                className="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-50"
              >
                Cancelar
              </button>
              <button
                type="button"
                id="btn-save-admin-token"
                onClick={handleSaveToken}
                className="rounded-lg bg-teal-700 px-3 py-1.5 text-xs font-semibold text-white hover:bg-teal-800"
              >
                Guardar token
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
