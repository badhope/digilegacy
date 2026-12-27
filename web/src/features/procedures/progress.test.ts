import { describe, expect, it } from "vitest";
import {
  PROCEDURE_PROGRESS_KEY,
  loadProcedureProgress,
  procedureDoneCount,
  saveProcedureProgress,
  toggleProcedureStep,
  type ProcedureProgressMap,
} from "./progress";

function memoryStorage() {
  const store = new Map<string, string>();
  return {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => void store.set(key, value),
    dump: () => Object.fromEntries(store.entries()),
  };
}

describe("procedure step progress", () => {
  it("toggles a step on and off and keeps indexes sorted", () => {
    let state: ProcedureProgressMap = {};
    state = toggleProcedureStep(state, "death-certificate", 2, 3);
    state = toggleProcedureStep(state, "death-certificate", 0, 3);
    expect(state["death-certificate"]).toEqual([0, 2]);
    expect(procedureDoneCount(state, "death-certificate", 3)).toBe(2);
    state = toggleProcedureStep(state, "death-certificate", 0, 3);
    expect(state["death-certificate"]).toEqual([2]);
    state = toggleProcedureStep(state, "death-certificate", 2, 3);
    expect(state["death-certificate"]).toBeUndefined();
  });

  it("ignores out-of-range step indexes", () => {
    const state = toggleProcedureStep({}, "item", 5, 3);
    expect(state).toEqual({});
    expect(toggleProcedureStep({ item: [1] }, "item", -1, 3)).toEqual({ item: [1] });
  });

  it("round-trips through storage and tolerates broken data", () => {
    const storage = memoryStorage();
    saveProcedureProgress(storage, { "death-certificate": [1, 0, 1] });
    expect(storage.getItem(PROCEDURE_PROGRESS_KEY)).toBe('{"death-certificate":[0,1]}');
    expect(loadProcedureProgress(storage)).toEqual({ "death-certificate": [0, 1] });
    storage.setItem(PROCEDURE_PROGRESS_KEY, "{bad json");
    expect(loadProcedureProgress(storage)).toEqual({});
    storage.setItem(PROCEDURE_PROGRESS_KEY, JSON.stringify({ ok: [2, "x", -1, 2], bad: "nope" }));
    expect(loadProcedureProgress(storage)).toEqual({ ok: [2] });
    expect(loadProcedureProgress(null)).toEqual({});
  });
});