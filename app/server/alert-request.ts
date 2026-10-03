import { ClientRequestError } from "../domain/errors.ts";

const MAX_ALERT_IDS = 100;

/** An explicit empty list means “mark all”; absent or malformed lists are rejected. */
export function parseAlertReadRequest(body: Record<string, unknown>): number[] {
  const value = body.ids;
  if (!Array.isArray(value)) {
    throw new ClientRequestError("Le champ ids doit être une liste d’identifiants.");
  }
  if (value.length > MAX_ALERT_IDS) {
    throw new ClientRequestError(`Une requête peut contenir au maximum ${MAX_ALERT_IDS} alertes.`);
  }
  if (!value.every((id): id is number => typeof id === "number" && Number.isSafeInteger(id) && id > 0)) {
    throw new ClientRequestError("Chaque identifiant d’alerte doit être un entier positif valide.");
  }
  return [...new Set(value)];
}
