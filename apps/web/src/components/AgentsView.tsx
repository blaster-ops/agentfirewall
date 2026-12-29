import { KeyRound, ShieldCheck, Terminal } from "lucide-react";
import type { AgentKeyView, Tenant } from "../types";
import { formatTimestamp } from "../lib/api";

interface AgentsViewProps {
  agents: AgentKeyView[];
  tenant: Tenant | null;
  loading: boolean;
}

export function AgentsView({ agents, tenant, loading }: AgentsViewProps) {
  const curlExample = `curl -X POST http://localhost:8080/v1/proxy/tool-call \\
  -H "Content-Type: application/json" \\
  -H "X-API-Key: <YOUR_AGENT_API_KEY>" \\
  -d '{"tool_name":"crm.read_customer","arguments":{"customer_id":"cust_1042"}}'`;

  return (
    <div className="space-y-6">
      <section className="afw-card overflow-hidden">
        <div className="flex flex-col gap-2 border-b border-slate-200 px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h2 className="text-base font-semibold text-slate-900">
              Agentes registrados
            </h2>
            <p className="mt-0.5 text-sm text-slate-500">
              Claves autenticadas por hash SHA-256 con aislamiento estricto para{" "}
              <span className="font-medium text-slate-800">
                {tenant?.name ?? "tenant activo"}
              </span>
              .
            </p>
          </div>
          {tenant && (
            <div className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 font-mono text-xs text-slate-600">
              <ShieldCheck className="h-3.5 w-3.5 text-teal-700" />
              tenant: {tenant.id}
            </div>
          )}
        </div>

        {loading && agents.length === 0 ? (
          <div className="px-5 py-10 text-center text-sm text-slate-500">
            Cargando agentes...
          </div>
        ) : agents.length === 0 ? (
          <div className="px-5 py-10 text-center text-sm text-slate-500">
            No hay agentes registrados para este tenant.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-slate-200 bg-slate-50 text-xs font-medium uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="px-5 py-2.5">Agente</th>
                  <th className="px-5 py-2.5">Prefijo de clave</th>
                  <th className="px-5 py-2.5">Cuota RPM</th>
                  <th className="px-5 py-2.5">Estado</th>
                  <th className="px-5 py-2.5">Registrado</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200">
                {agents.map((agent) => (
                  <tr key={agent.id} className="hover:bg-slate-50/70">
                    <td className="px-5 py-3">
                      <div className="flex items-center gap-2">
                        <KeyRound className="h-4 w-4 text-teal-700" />
                        <span className="font-medium text-slate-900">
                          {agent.agent_name}
                        </span>
                      </div>
                    </td>
                    <td className="px-5 py-3 font-mono text-xs text-slate-600">
                      {agent.key_prefix || "afw_"}••••••••
                    </td>
                    <td className="px-5 py-3 font-mono text-xs text-slate-700">
                      {agent.rate_limit_rpm} req/min
                    </td>
                    <td className="px-5 py-3">
                      <span
                        className={`inline-block rounded-full border px-2 py-0.5 text-xs font-medium ${
                          agent.is_active
                            ? "border-emerald-200 bg-emerald-50 text-emerald-800"
                            : "border-slate-200 bg-slate-100 text-slate-600"
                        }`}
                      >
                        {agent.is_active ? "Activo" : "Revocado"}
                      </span>
                    </td>
                    <td className="px-5 py-3 text-xs text-slate-500">
                      {formatTimestamp(agent.created_at)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      <section className="afw-card p-5">
        <div className="mb-3 flex items-center gap-2">
          <Terminal className="h-4 w-4 text-teal-700" />
          <h3 className="text-sm font-semibold text-slate-900">
            Prueba rápida vía Data Plane
          </h3>
        </div>
        <pre className="overflow-x-auto rounded-lg bg-slate-900 p-4 font-mono text-xs leading-relaxed text-slate-100">
          {curlExample}
        </pre>
        <p className="mt-2.5 text-xs text-slate-500">
          Por seguridad, las API keys nunca se devuelven desde PostgreSQL ni se registran en logs. Usa el valor de <code className="rounded bg-slate-100 px-1 py-0.5">DEMO_AGENT_API_KEY</code> de tu archivo <code className="rounded bg-slate-100 px-1 py-0.5">.env</code> local.
        </p>
      </section>
    </div>
  );
}
