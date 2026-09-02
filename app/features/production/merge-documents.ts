export type MergeConflict = { path: string; local: unknown; remote: unknown };
const equal = (a: unknown, b: unknown) =>
  JSON.stringify(a) === JSON.stringify(b);
const object = (v: unknown): v is Record<string, unknown> =>
  Boolean(v) && typeof v === "object" && !Array.isArray(v);

/** Three-way merge: preserve disjoint edits, require a decision for the same field. */
export function mergeDocuments<T>(
  base: T,
  local: T,
  remote: T,
  preference: "local" | "remote" = "local",
) {
  const conflicts: MergeConflict[] = [];
  function visit(b: unknown, l: unknown, r: unknown, path: string): unknown {
    if (
      path === "revision" ||
      path === "updatedAt" ||
      path === "workflow" ||
      path === "origin"
    )
      return r;
    if (equal(l, r)) return l;
    if (equal(l, b)) return r;
    if (equal(r, b)) return l;
    if (object(b) && object(l) && object(r)) {
      const result: Record<string, unknown> = {};
      for (const k of new Set([
        ...Object.keys(b),
        ...Object.keys(l),
        ...Object.keys(r),
      ])) {
        if (["__proto__", "constructor", "prototype"].includes(k)) continue;
        const value = visit(b[k], l[k], r[k], path ? `${path}.${k}` : k);
        if (value !== undefined) result[k] = value;
      }
      return result;
    }
    if (
      Array.isArray(b) &&
      Array.isArray(l) &&
      Array.isArray(r) &&
      [...b, ...l, ...r].every((v) => object(v) && typeof v.id === "string")
    ) {
      const byId = (values: unknown[]) =>
        new Map(values.map((v) => [(v as { id: string }).id, v]));
      const bm = byId(b),
        lm = byId(l),
        rm = byId(r);
      return [
        ...new Set([...r.map((v) => v.id), ...l.map((v) => v.id)]),
      ].flatMap((id) => {
        const value = visit(
          bm.get(id),
          lm.get(id),
          rm.get(id),
          `${path}[${id}]`,
        );
        return value === undefined ? [] : [value];
      });
    }
    conflicts.push({ path, local: l, remote: r });
    return preference === "local" ? l : r;
  }
  return { merged: visit(base, local, remote, "") as T, conflicts };
}
