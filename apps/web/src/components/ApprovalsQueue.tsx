import { useState } from "react";
import {
  CheckCircle2,
  Clock,
  ChevronDown,
  ChevronRight,
  XCircle,
} from "lucide-react";
import type { ApprovalRequestView } from "../types";
import { formatExpiry, formatTimestamp } from "../lib/api";

interface ApprovalsQueueProps {
  approvals: ApprovalRequestView[];
  loading: boolean;
  onApprove: (id: string) => Promise<void>;
  onReject: (id: string) => Promise<void>;
}

const STATUS_STYLES: Record<string, string> = {
  PENDING: "bg-amber-50 text-amber-800 border-amber-200",
  APPROVED: "bg-emerald-50 text-emerald-800 border-emerald-200",
  REJECTED: "bg-rose-50 text-rose-800 border-rose-200",
};

export function ApprovalsQueue({
  approvals,
  loading,
  onApprove,
  onReject,
}: ApprovalsQueueProps) {
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [busyId, setBusyId] = useState<string | null>(null);

  const pending = approvals.filter((a) => a.status === "PENDING");
  const history = approvals.filter((a) => a.status !== "PENDING");

  const toggleExpand = (id: string) => {
    setExpanded((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const handleAction = async (
    id: string,
    fn: (targetId: string) => Promise<void>
  ) => {
    setBusyId(id);
    try {
      await fn(id);
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="space-y-6">
      <section className="afw-card overflow-hidden">
        <div className="flex items-center justify-between border-b border-slate-200 px-5 py-4">
          <div>
            <h2 className="text-base font-semibold text-slate-900">
              Cola de aprobaciones pendientes
            </h2>
            <p className="mt-0.5 text-sm text-slate-500">
              Llamadas interceptadas con política <code className="text-xs font-medium text-amber-700">REQUIRE_APPROVAL</code> esperando revisión humana.
            </p>
          </div>
          <span className="inline-flex items-center gap-1.5 rounded-full border border-amber-200 bg-amber-50 px-2.5 py-1 text-xs font-semibold text-amber-800">
            <Clock className="h-3.5 w-3.5" />
            {pending.length} pendiente{pending.length === 1 ? "" : "s"}
          </span>
        </div>

        {loading && pending.length === 0 ? (
          <div className="px-5 py-10 text-center text-sm text-slate-500">
            Cargando solicitudes...
          </div>
        ) : pending.length === 0 ? (
          <div className="px-5 py-10 text-center">
            <CheckCircle2 className="mx-auto h-8 w-8 text-emerald-500" />
            <p className="mt-2 text-sm font-medium text-slate-800">
              No hay solicitudes pendientes
            </p>
            <p className="mt-1 text-xs text-slate-500">
              Ejecuta <code className="rounded bg-slate-100 px-1.5 py-0.5">./infra/docker/simulate.sh</code> para disparar un evento de prueba.
            </p>
          </div>
        ) : (
          <div className="divide-y divide-slate-200">
            {pending.map((item) => {
              const isOpen = !!expanded[item.id];
              const expired = new Date(item.expires_at).getTime() <= Date.now();
              const isBusy = busyId === item.id;
              return (
                <article
                  key={item.id}
                  id={`approval-card-${item.id}`}
                  className="px-5 py-4 transition-colors hover:bg-slate-50/70"
                >
                  <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
                    <div className="min-w-0 flex-1 space-y-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-mono text-sm font-semibold text-slate-900">
                          {item.tool_name}
                        </span>
                        <span
                          className={`rounded-full border px-2 py-0.5 text-xs font-medium ${STATUS_STYLES[item.status]}`}
                        >
                          {item.status}
                        </span>
                        <span className="text-xs text-slate-500">
                          {item.agent_name}
                        </span>
                      </div>
                      <p className="text-sm text-slate-600">{item.reason}</p>
                      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-500">
                        <span>Creada: {formatTimestamp(item.created_at)}</span>
                        <span
                          className={
                            expired
                              ? "font-medium text-rose-600"
                              : "font-medium text-amber-700"
                          }
                        >
                          {formatExpiry(item.expires_at)}
                        </span>
                        <button
                          type="button"
                          onClick={() => toggleExpand(item.id)}
                          className="inline-flex items-center gap-1 font-medium text-teal-700 hover:text-teal-800"
                        >
                          {isOpen ? (
                            <ChevronDown className="h-3.5 w-3.5" />
                          ) : (
                            <ChevronRight className="h-3.5 w-3.5" />
                          )}
                          {isOpen ? "Ocultar payload" : "Ver payload JSON"}
                        </button>
                      </div>
                    </div>

                    <div className="flex shrink-0 items-center gap-2">
                      <button
                        type="button"
                        id={`btn-approve-${item.id}`}
                        disabled={isBusy || expired}
                        onClick={() => handleAction(item.id, onApprove)}
                        className="inline-flex items-center gap-1.5 rounded-lg bg-teal-700 px-3 py-1.5 text-xs font-semibold text-white transition-colors hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-50"
                      >
                        <CheckCircle2 className="h-3.5 w-3.5" />
                        Aprobar
                      </button>
                      <button
                        type="button"
                        id={`btn-reject-${item.id}`}
                        disabled={isBusy || expired}
                        onClick={() => handleAction(item.id, onReject)}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-rose-300 bg-white px-3 py-1.5 text-xs font-semibold text-rose-700 transition-colors hover:bg-rose-50 disabled:cursor-not-allowed disabled:opacity-50"
                      >
                        <XCircle className="h-3.5 w-3.5" />
                        Rechazar
                      </button>
                    </div>
                  </div>

                  {isOpen && (
                    <pre className="mt-3 overflow-x-auto rounded-lg border border-slate-200 bg-slate-900 p-3 font-mono text-xs text-slate-100">
                      {JSON.stringify(item.payload_json, null, 2)}
                    </pre>
                  )}
                </article>
              );
            })}
          </div>
        )}
      </section>

      <section className="afw-card overflow-hidden">
        <div className="border-b border-slate-200 px-5 py-3.5">
          <h3 className="text-sm font-semibold text-slate-900">
            Historial de decisiones recientes
          </h3>
        </div>
        {history.length === 0 ? (
          <div className="px-5 py-6 text-center text-xs text-slate-500">
            Aún no hay aprobaciones resueltas.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-slate-200 bg-slate-50 text-xs font-medium uppercase tracking-wide text-slate-500">
                <tr>
                  <th className="px-5 py-2.5">Herramienta</th>
                  <th className="px-5 py-2.5">Agente</th>
                  <th className="px-5 py-2.5">Estado</th>
                  <th className="px-5 py-2.5">Decidido por</th>
                  <th className="px-5 py-2.5">Fecha</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200">
                {history.map((item) => (
                  <tr key={item.id} className="hover:bg-slate-50/70">
                    <td className="px-5 py-3 font-mono text-xs font-medium text-slate-900">
                      {item.tool_name}
                    </td>
                    <td className="px-5 py-3 text-xs text-slate-600">
                      {item.agent_name}
                    </td>
                    <td className="px-5 py-3">
                      <span
                        className={`inline-block rounded-full border px-2 py-0.5 text-xs font-medium ${STATUS_STYLES[item.status]}`}
                      >
                        {item.status}
                      </span>
                    </td>
                    <td className="px-5 py-3 text-xs text-slate-600">
                      {item.decided_by || "—"}
                    </td>
                    <td className="px-5 py-3 text-xs text-slate-500">
                      {item.decided_at ? formatTimestamp(item.decided_at) : "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
