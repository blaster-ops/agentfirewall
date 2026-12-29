import { Search } from "lucide-react";
import type { AuditDecision, AuditLogView } from "../types";
import { formatTimestamp } from "../lib/api";

interface AuditTimelineProps {
  logs: AuditLogView[];
  loading: boolean;
  decisionFilter: string;
  toolQuery: string;
  onDecisionFilterChange: (value: string) => void;
  onToolQueryChange: (value: string) => void;
}

const DECISION_STYLES: Record<AuditDecision, string> = {
  ALLOW: "bg-emerald-50 text-emerald-800 border-emerald-200",
  DENY: "bg-rose-50 text-rose-800 border-rose-200",
  REQUIRE_APPROVAL: "bg-amber-50 text-amber-800 border-amber-200",
  RATE_LIMITED: "bg-slate-100 text-slate-700 border-slate-300",
};

const FILTERS = ["ALL", "ALLOW", "DENY", "REQUIRE_APPROVAL", "RATE_LIMITED"];

export function AuditTimeline({
  logs,
  loading,
  decisionFilter,
  toolQuery,
  onDecisionFilterChange,
  onToolQueryChange,
}: AuditTimelineProps) {
  return (
    <section className="afw-card overflow-hidden">
      <div className="flex flex-col gap-3 border-b border-slate-200 px-5 py-4 lg:flex-row lg:items-center lg:justify-between">
        <div>
          <h2 className="text-base font-semibold text-slate-900">
            Línea de tiempo de auditoría
          </h2>
          <p className="mt-0.5 text-sm text-slate-500">
            Últimas 100 invocaciones registradas en PostgreSQL (<code className="text-xs">audit_logs</code>).
          </p>
        </div>

        <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-4 w-4 text-slate-400" />
            <input
              id="audit-tool-search"
              type="text"
              value={toolQuery}
              onChange={(e) => onToolQueryChange(e.target.value)}
              placeholder="Filtrar herramienta..."
              className="w-full rounded-lg border border-slate-300 bg-white py-1.5 pl-8 pr-3 text-xs focus:border-teal-600 focus:outline-none focus:ring-2 focus:ring-teal-600/20 sm:w-52"
            />
          </div>
          <div className="flex flex-wrap gap-1">
            {FILTERS.map((filter) => (
              <button
                key={filter}
                type="button"
                onClick={() => onDecisionFilterChange(filter)}
                className={`rounded-md border px-2.5 py-1 text-xs font-medium transition-colors ${
                  decisionFilter === filter
                    ? "border-teal-700 bg-teal-700 text-white"
                    : "border-slate-200 bg-white text-slate-600 hover:bg-slate-50"
                }`}
              >
                {filter === "ALL" ? "Todas" : filter}
              </button>
            ))}
          </div>
        </div>
      </div>

      {loading && logs.length === 0 ? (
        <div className="px-5 py-10 text-center text-sm text-slate-500">
          Cargando registros de auditoría...
        </div>
      ) : logs.length === 0 ? (
        <div className="px-5 py-10 text-center text-sm text-slate-500">
          No hay eventos que coincidan con los filtros actuales.
        </div>
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-slate-200 bg-slate-50 text-xs font-medium uppercase tracking-wide text-slate-500">
              <tr>
                <th className="px-5 py-2.5">Fecha</th>
                <th className="px-5 py-2.5">Agente</th>
                <th className="px-5 py-2.5">Herramienta</th>
                <th className="px-5 py-2.5">Decisión</th>
                <th className="px-5 py-2.5">Motivo</th>
                <th className="px-5 py-2.5 text-right">Latencia</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200">
              {logs.map((entry) => (
                <tr key={entry.id} className="hover:bg-slate-50/70">
                  <td className="whitespace-nowrap px-5 py-3 text-xs text-slate-500">
                    {formatTimestamp(entry.created_at)}
                  </td>
                  <td className="whitespace-nowrap px-5 py-3 text-xs font-medium text-slate-800">
                    {entry.agent_name}
                  </td>
                  <td className="whitespace-nowrap px-5 py-3">
                    <code className="rounded bg-slate-100 px-1.5 py-0.5 font-mono text-xs text-slate-900">
                      {entry.tool_name}
                    </code>
                  </td>
                  <td className="whitespace-nowrap px-5 py-3">
                    <span
                      className={`inline-block rounded-full border px-2 py-0.5 text-xs font-semibold ${DECISION_STYLES[entry.decision]}`}
                    >
                      {entry.decision}
                    </span>
                  </td>
                  <td className="max-w-md px-5 py-3 text-xs text-slate-600">
                    {entry.reason}
                  </td>
                  <td className="whitespace-nowrap px-5 py-3 text-right font-mono text-xs text-slate-600">
                    {entry.latency_ms} ms
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
