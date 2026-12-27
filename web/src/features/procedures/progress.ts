export const PROCEDURE_PROGRESS_KEY = "digilegacy.procedureProgress.v1";

export type ProcedureProgressMap = Record<string, number[]>;

export function loadProcedureProgress(storage: Pick<Storage, "getItem"> | null | undefined): ProcedureProgressMap {
  if (!storage) return {};
  try {
    const raw = storage.getItem(PROCEDURE_PROGRESS_KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : {};
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const next: ProcedureProgressMap = {};
    for (const [key, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (!Array.isArray(value)) continue;
      const indexes = [...new Set(value.filter((index): index is number => Number.isInteger(index) && index >= 0))].sort((a, b) => a - b);
      if (indexes.length) next[key] = indexes;
    }
    return next;
  } catch {
    return {};
  }
}

export function saveProcedureProgress(storage: Pick<Storage, "setItem"> | null | undefined, value: ProcedureProgressMap): void {
  if (!storage) return;
  try {
    const normalized: ProcedureProgressMap = {};
    for (const [key, indexes] of Object.entries(value)) {
      const clean = [...new Set(indexes.filter((index) => Number.isInteger(index) && index >= 0))].sort((a, b) => a - b);
      if (clean.length) normalized[key] = clean;
    }
    storage.setItem(PROCEDURE_PROGRESS_KEY, JSON.stringify(normalized));
  } catch {
    // Progress is a local convenience; storage failures must not block the guide.
  }
}

export function toggleProcedureStep(
  value: ProcedureProgressMap,
  id: string,
  index: number,
  stepCount: number,
): ProcedureProgressMap {
  if (!Number.isInteger(index) || index < 0 || index >= stepCount) return value;
  const current = (value[id] ?? []).filter((item) => item >= 0 && item < stepCount);
  const next = current.includes(index) ? current.filter((item) => item !== index) : [...current, index].sort((a, b) => a - b);
  const updated: ProcedureProgressMap = { ...value };
  if (next.length) updated[id] = next;
  else delete updated[id];
  return updated;
}

export function procedureDoneCount(value: ProcedureProgressMap, id: string, stepCount: number): number {
  return (value[id] ?? []).filter((index) => Number.isInteger(index) && index >= 0 && index < stepCount).length;
}