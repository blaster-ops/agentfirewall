import { useState, type FormEvent } from "react";
import { Pencil, Plus, Trash2, X } from "lucide-react";
import type { Policy, PolicyAction, PolicyPayload } from "../types";

interface PoliciesViewProps {
  policies: Policy[];
  loading: boolean;
  onCreate: (payload: PolicyPayload) => Promise<void>;
  onUpdate: (id: string, payload: Partial<PolicyPayload>) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
}

const ACTION_STYLES: Record<PolicyAction, string> = {
  ALLOW: "bg-emerald-50 text-emerald-800 border-emerald-200",
  DENY: "bg-rose-50 text-rose-800 border-rose-200",
  REQUIRE_APPROVAL: "bg-amber-50 text-amber-800 border-amber-200",
};

const EMPTY_FORM = {
  name: "",
  tool_pattern: "",
  action: "DENY" as PolicyAction,
  priority: 100,
  conditionsText: "{}",
  is_active: true,
};

export function PoliciesView({
  policies,
  loading,
  onCreate,
  onUpdate,
  onDelete,
}: PoliciesViewProps) {
  const [modalOpen, setModalOpen] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [form, setForm] = useState(EMPTY_FORM);
  const [formError, setFormError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const openCreate = () => {
    setEditingId(null);
    setForm(EMPTY_FORM);
    setFormError(null);
    setModalOpen(true);
  };

  const openEdit = (policy: Policy) => {
    setEditingId(policy.id);
    setForm({
      name: policy.name,
      tool_pattern: policy.tool_pattern,
      action: policy.action,
      priority: policy.priority,
      conditionsText: JSON.stringify(policy.conditions_json ?? {}, null, 2),
      is_active: policy.is_active,
    });
    setFormError(null);
    setModalOpen(true);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);

    if (!form.tool_pattern.trim()) {
      setFormError("El patrón de herramienta es obligatorio (ej. payments.*).");
      return;
    }

    let parsedConditions: Record<string, unknown>;
    try {
      const value = JSON.parse(form.conditionsText || "{}");
      if (!value || typeof value !== "object" || Array.isArray(value)) {
        setFormError("conditions_json debe ser un objeto JSON válido.");
        return;
      }
      parsedConditions = value as Record<string, unknown>;
    } catch {
      setFormError("El JSON de condiciones contiene un error de sintaxis.");
      return;
    }

    const payload: PolicyPayload = {
      name: form.name.trim(),
      tool_pattern: form.tool_pattern.trim(),
      action: form.action,
      priority: Number(form.priority),
      conditions_json: parsedConditions,
      is_active: form.is_active,
    };

    setSubmitting(true);
    try {
      if (editingId) {
        await onUpdate(editingId, payload);
      } else {
        await onCreate(payload);
      }
      setModalOpen(false);
    } catch (err) {
      setFormError(
        err instanceof Error ? err.message : "No se pudo guardar la política."
      );
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <section className="afw-card overflow-hidden">
      <div className="flex flex-col gap-3 border-b border-slate-200 px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <h2 className="text-base font-semibold text-slate-900">
            Reglas de seguridad deterministas
          </h2>
          <p className="mt-0.5 text-sm text-slate-500">
            Evaluadas en orden ascendente de prioridad (<span className="font-mono text-xs">10</span> antes que <span className="font-mono text-xs">50</span>). Política por defecto: <span className="font-medium text-rose-700">DENY</span>.
          </p>
        </div>
        <button
          type="button"
          id="btn-new-policy"
          onClick={openCreate}
          className="inline-flex items-center gap-1.5 self-start rounded-lg bg-teal-700 px-3.5 py-2 text-xs font-semibold text-white transition-colors hover:bg-teal-800 sm:self-auto"
        >
          <Plus className="h-4 w-4" />
          Nueva regla
        </button>
      </div>

      {loading && policies.length === 0 ? (
        <div className="px-5 py-10 text-center text-sm text-slate-500">
          Cargando políticas...
        </div>
      ) : policies.length === 0 ? (
        <div className="px-5 py-10 text-center text-sm text-slate-500">
          No hay políticas registradas para este tenant.
        </div>
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-slate-200 bg-slate-50 text-xs font-medium uppercase tracking-wide text-slate-500">
              <tr>
                <th className="px-5 py-2.5">Prioridad</th>
                <th className="px-5 py-2.5">Regla</th>
                <th className="px-5 py-2.5">Patrón</th>
                <th className="px-5 py-2.5">Acción</th>
                <th className="px-5 py-2.5">Condiciones</th>
                <th className="px-5 py-2.5">Estado</th>
                <th className="px-5 py-2.5 text-right">Acciones</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200">
              {policies.map((policy) => (
                <tr key={policy.id} className="hover:bg-slate-50/70">
                  <td className="px-5 py-3 font-mono text-xs font-semibold text-slate-700">
                    {policy.priority}
                  </td>
                  <td className="px-5 py-3 text-sm font-medium text-slate-900">
                    {policy.name || "Sin nombre"}
                  </td>
                  <td className="px-5 py-3">
                    <code className="rounded bg-slate-100 px-2 py-0.5 font-mono text-xs text-slate-800">
                      {policy.tool_pattern}
                    </code>
                  </td>
                  <td className="px-5 py-3">
                    <span
                      className={`inline-block rounded-full border px-2 py-0.5 text-xs font-semibold ${ACTION_STYLES[policy.action]}`}
                    >
                      {policy.action}
                    </span>
                  </td>
                  <td className="px-5 py-3 font-mono text-xs text-slate-500">
                    {JSON.stringify(policy.conditions_json)}
                  </td>
                  <td className="px-5 py-3">
                    <button
                      type="button"
                      onClick={() =>
                        onUpdate(policy.id, { is_active: !policy.is_active })
                      }
                      className={`rounded-full border px-2.5 py-0.5 text-xs font-medium transition-colors ${
                        policy.is_active
                          ? "border-teal-200 bg-teal-50 text-teal-800 hover:bg-teal-100"
                          : "border-slate-200 bg-slate-100 text-slate-600 hover:bg-slate-200"
                      }`}
                    >
                      {policy.is_active ? "Activa" : "Inactiva"}
                    </button>
                  </td>
                  <td className="px-5 py-3 text-right">
                    <div className="inline-flex items-center gap-1">
                      <button
                        type="button"
                        aria-label={`Editar ${policy.name}`}
                        onClick={() => openEdit(policy)}
                        className="rounded-md p-1.5 text-slate-500 transition-colors hover:bg-slate-100 hover:text-slate-900"
                      >
                        <Pencil className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        aria-label={`Eliminar ${policy.name}`}
                        onClick={() => {
                          if (
                            window.confirm(
                              `¿Eliminar la política "${policy.name || policy.tool_pattern}"?`
                            )
                          ) {
                            void onDelete(policy.id);
                          }
                        }}
                        className="rounded-md p-1.5 text-slate-500 transition-colors hover:bg-rose-50 hover:text-rose-700"
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {modalOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4 backdrop-blur-[1px]">
          <div className="w-full max-w-lg rounded-xl border border-slate-200 bg-white shadow-xl">
            <div className="flex items-center justify-between border-b border-slate-200 px-5 py-4">
              <h3 className="text-base font-semibold text-slate-900">
                {editingId ? "Editar política" : "Crear política"}
              </h3>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-700"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <form onSubmit={handleSubmit} className="space-y-4 p-5">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Nombre descriptivo
                </label>
                <input
                  id="policy-name-input"
                  type="text"
                  value={form.name}
                  onChange={(e) => setForm({ ...form, name: e.target.value })}
                  placeholder="Ej. Bloquear borrado masivo"
                  className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none focus:ring-2 focus:ring-teal-600/20"
                />
              </div>

              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-700">
                    Patrón de herramienta (glob)
                  </label>
                  <input
                    id="policy-pattern-input"
                    type="text"
                    required
                    value={form.tool_pattern}
                    onChange={(e) =>
                      setForm({ ...form, tool_pattern: e.target.value })
                    }
                    placeholder="crm.read_* | payments.* | *"
                    className="w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm focus:border-teal-600 focus:outline-none focus:ring-2 focus:ring-teal-600/20"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-700">
                    Prioridad (menor = primero)
                  </label>
                  <input
                    id="policy-priority-input"
                    type="number"
                    required
                    value={form.priority}
                    onChange={(e) =>
                      setForm({ ...form, priority: Number(e.target.value) })
                    }
                    className="w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm focus:border-teal-600 focus:outline-none focus:ring-2 focus:ring-teal-600/20"
                  />
                </div>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Acción
                </label>
                <select
                  id="policy-action-select"
                  value={form.action}
                  onChange={(e) =>
                    setForm({ ...form, action: e.target.value as PolicyAction })
                  }
                  className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:border-teal-600 focus:outline-none focus:ring-2 focus:ring-teal-600/20"
                >
                  <option value="ALLOW">ALLOW — Permitir ejecución</option>
                  <option value="REQUIRE_APPROVAL">
                    REQUIRE_APPROVAL — Enviar a cola humana
                  </option>
                  <option value="DENY">DENY — Bloquear inmediatamente</option>
                </select>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Condiciones JSON (opcional)
                </label>
                <textarea
                  id="policy-conditions-input"
                  rows={4}
                  value={form.conditionsText}
                  onChange={(e) =>
                    setForm({ ...form, conditionsText: e.target.value })
                  }
                  className="w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-xs focus:border-teal-600 focus:outline-none focus:ring-2 focus:ring-teal-600/20"
                />
                <p className="mt-1 text-xs text-slate-500">
                  Soporta <code className="text-[11px]">builtin_guardrails</code>, <code className="text-[11px]">arg_keywords</code> y <code className="text-[11px]">arg_regex</code>.
                </p>
              </div>

              <label className="flex items-center gap-2 text-sm text-slate-700">
                <input
                  type="checkbox"
                  checked={form.is_active}
                  onChange={(e) =>
                    setForm({ ...form, is_active: e.target.checked })
                  }
                  className="h-4 w-4 rounded border-slate-300 text-teal-700 focus:ring-teal-600"
                />
                Regla activa
              </label>

              {formError && (
                <p className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-700">
                  {formError}
                </p>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setModalOpen(false)}
                  className="rounded-lg border border-slate-300 bg-white px-4 py-2 text-xs font-semibold text-slate-700 hover:bg-slate-50"
                >
                  Cancelar
                </button>
                <button
                  type="submit"
                  id="btn-save-policy"
                  disabled={submitting}
                  className="rounded-lg bg-teal-700 px-4 py-2 text-xs font-semibold text-white hover:bg-teal-800 disabled:opacity-50"
                >
                  {submitting
                    ? "Guardando..."
                    : editingId
                    ? "Guardar cambios"
                    : "Crear regla"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </section>
  );
}
