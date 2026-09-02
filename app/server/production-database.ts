import { ProductionError } from "../domain/production-workflow.ts";
let runtimePromise: Promise<{ DB?: D1Database }> | undefined;
export async function productionDatabase(): Promise<D1Database> {
  runtimePromise ??= import("cloudflare:workers")
    .then((m) => m.env as unknown as { DB?: D1Database })
    .catch(() => ({}));
  const db = (await runtimePromise).DB;
  if (!db)
    throw new ProductionError(
      "La base durable est indisponible. Le brouillon reste dans ce navigateur ; aucune sauvegarde serveur n’est annoncée.",
      503,
    );
  return db;
}
export async function ensureProductionHistory(db: D1Database) {
  await db.batch([
    db.prepare(
      "CREATE TABLE IF NOT EXISTS production_document_history (owner_user_id TEXT NOT NULL,kind TEXT NOT NULL,document_id TEXT NOT NULL,revision INTEGER NOT NULL,document_json TEXT NOT NULL,created_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,kind,document_id,revision))",
    ),
    db.prepare(
      "CREATE TABLE IF NOT EXISTS production_write_receipts (owner_user_id TEXT NOT NULL,kind TEXT NOT NULL,document_id TEXT NOT NULL,request_id TEXT NOT NULL,payload_hash TEXT NOT NULL,created_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,kind,document_id,request_id))",
    ),
  ]);
}
export async function payloadHash(value: unknown): Promise<string> {
  return Array.from(
    new Uint8Array(
      await crypto.subtle.digest(
        "SHA-256",
        new TextEncoder().encode(JSON.stringify(value)),
      ),
    ),
  )
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}
export async function requestAlreadyApplied(
  db: D1Database,
  owner: string,
  kind: string,
  id: string,
  requestId: string,
  hash: string,
) {
  const receipt = await db
    .prepare(
      "SELECT payload_hash AS hash FROM production_write_receipts WHERE owner_user_id=? AND kind=? AND document_id=? AND request_id=?",
    )
    .bind(owner, kind, id, requestId)
    .first<{ hash: string }>();
  if (receipt && receipt.hash !== hash)
    throw new ProductionError(
      "Cet identifiant d’action a déjà été utilisé avec un autre contenu.",
      409,
    );
  return Boolean(receipt);
}
export function receiptStatement(
  db: D1Database,
  owner: string,
  kind: string,
  id: string,
  requestId: string,
  hash: string,
  now: string,
) {
  return db
    .prepare(
      "INSERT INTO production_write_receipts (owner_user_id,kind,document_id,request_id,payload_hash,created_at) SELECT ?,?,?,?,?,? WHERE changes()=1",
    )
    .bind(owner, kind, id, requestId, hash, now);
}
export class RevisionConflict extends ProductionError {
  current: unknown;
  constructor(current: unknown) {
    super(
      "Une autre page a modifié ce dossier. Ton brouillon est conservé ; compare les versions avant de poursuivre.",
      409,
    );
    this.current = current;
  }
}
