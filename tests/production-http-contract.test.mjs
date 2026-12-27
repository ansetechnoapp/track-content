import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { ClientRequestError } from "../app/domain/errors.ts";
import { UnauthorizedError } from "../app/server/request-errors.ts";
import { normalizeChannelUrl, normalizeVideoUrl } from "../app/domain/youtube-url.ts";
import { normalizeTikTokProfileUrl, normalizeTikTokVideoUrl } from "../app/domain/tiktok-url.ts";
import { parseAlertReadRequest } from "../app/server/alert-request.ts";
import { assertSameOriginProductionRequest, productionFailure, readPlatform, readProductionJsonObject, readProductionRequestText, optionalStringArray } from "../app/server/production-http.ts";
import { ProductionError } from "../backend/domain/production-workflow.ts";
import { RevisionConflict } from "../app/server/production-database.ts";

const unavailableMessage = "Le service demandé est temporairement indisponible.";

function requestWithBody(body, origin = "https://track.test") {
  return new Request("https://track.test/api/write", {
    method: "POST",
    headers: { origin, "content-type": "application/json" },
    body,
  });
}

async function responseBody(response) {
  return response.json();
}

test("productionFailure garde les erreurs typées en 4xx et masque les erreurs inattendues en 503", async () => {
  const badInput = productionFailure(new ClientRequestError("Précondition invalide.", 422));
  assert.equal(badInput.status, 422);
  assert.deepEqual(await responseBody(badInput), { error: "Précondition invalide." });

  assert.equal(productionFailure(new UnauthorizedError()).status, 401);

  const forbidden = productionFailure(new ProductionError("Origine refusée.", 403));
  assert.equal(forbidden.status, 403);

  const conflict = productionFailure(new RevisionConflict({ revision: 7 }));
  assert.equal(conflict.status, 409);

  const invalidJson = productionFailure(new SyntaxError("Unexpected token"));
  assert.equal(invalidJson.status, 400);

  const unexpected = productionFailure(new Error("secret D1 detail"), { unavailableMessage });
  assert.equal(unexpected.status, 503);
  assert.deepEqual(await responseBody(unexpected), { error: unavailableMessage });

  const defaultUnexpected = productionFailure(new Error("secret D1 detail"));
  assert.equal(defaultUnexpected.status, 503);
  assert.equal((await responseBody(defaultUnexpected)).error, "La sauvegarde durable est indisponible. Ton brouillon est conservé ; réessaie après le rétablissement du serveur.");
});

test("readProductionJsonObject borne et valide les corps JSON entrants", async () => {
  await assert.rejects(readProductionJsonObject(requestWithBody("{")), (error) => {
    assert.equal(productionFailure(error).status, 400);
    return error instanceof SyntaxError;
  });

  await assert.rejects(readProductionJsonObject(requestWithBody("null")), (error) => {
    assert.ok(error instanceof ProductionError);
    assert.equal(productionFailure(error).status, 400);
    return true;
  });

  await assert.rejects(readProductionJsonObject(requestWithBody("[]")), (error) => {
    assert.ok(error instanceof ProductionError);
    assert.equal(productionFailure(error).status, 400);
    return true;
  });

  await assert.rejects(readProductionJsonObject(requestWithBody(new Uint8Array([0xff]))), (error) => {
    assert.ok(error instanceof ProductionError);
    assert.equal(productionFailure(error).status, 400);
    return true;
  });

  const oversizedPayload = `{"value":"${"a".repeat(5 * 1024 * 1024)}"}`;
  await assert.rejects(readProductionJsonObject(requestWithBody(oversizedPayload)), (error) => {
    assert.ok(error instanceof ProductionError);
    assert.equal(productionFailure(error).status, 413);
    return true;
  });

  await assert.rejects(readProductionJsonObject(requestWithBody("{}", "https://attacker.test")), (error) => {
    assert.ok(error instanceof ProductionError);
    assert.equal(productionFailure(error).status, 403);
    return true;
  });
});

test("readProductionRequestText rejette un flux trop grand sans Content-Length déclaré", async () => {
  const body = new ReadableStream({
    start(controller) {
      controller.enqueue(new Uint8Array([1, 2, 3, 4]));
      controller.close();
    },
  });
  const request = new Request("https://track.test/api/write", {
    method: "POST",
    headers: { origin: "https://track.test" },
    body,
    duplex: "half",
  });
  assert.equal(request.headers.has("content-length"), false);
  await assert.rejects(readProductionRequestText(request, { maxBytes: 3, tooLargeMessage: "Flux trop grand." }), (error) => {
    assert.ok(error instanceof ProductionError);
    assert.equal(productionFailure(error).status, 413);
    return true;
  });
});

test("les mutations sensibles exigent une origine même origine explicite", () => {
  const sameOrigin = new Request("https://track.test/api/write", {
    method: "POST",
    headers: { origin: "https://track.test" },
  });
  assert.doesNotThrow(() => assertSameOriginProductionRequest(sameOrigin));

  const missingOrigin = new Request("https://track.test/api/write", { method: "POST" });
  assert.throws(() => assertSameOriginProductionRequest(missingOrigin), (error) => productionFailure(error).status === 403);

  const foreignOrigin = new Request("https://track.test/api/write", {
    method: "POST",
    headers: { origin: "https://attacker.test" },
  });
  assert.throws(() => assertSameOriginProductionRequest(foreignOrigin), (error) => productionFailure(error).status === 403);
});

test("les champs plateforme et channelIds rejettent les formes invalides sans élargir la sélection", () => {
  assert.equal(readPlatform(undefined), "youtube");
  assert.equal(readPlatform("tiktok"), "tiktok");
  assert.throws(() => readPlatform("unknown"), ClientRequestError);
  assert.deepEqual(optionalStringArray(undefined, "channelIds", 10), []);
  assert.deepEqual(optionalStringArray([" channel-a ", "channel-a", "channel-b"], "channelIds", 10), ["channel-a", "channel-b"]);
  assert.throws(() => optionalStringArray("channel-a", "channelIds", 10), ClientRequestError);
  assert.throws(() => optionalStringArray(["channel-a", 3], "channelIds", 10), ClientRequestError);
  assert.throws(() => optionalStringArray([""], "channelIds", 10), ClientRequestError);
  assert.throws(() => optionalStringArray(Array.from({ length: 11 }, (_, index) => `id-${index}`), "channelIds", 10), ClientRequestError);
});

test("les services classent les préconditions métier et URL comme erreurs client", async () => {
  assert.throws(() => normalizeVideoUrl("https://example.test/video"), ClientRequestError);
  assert.throws(() => normalizeChannelUrl("https://example.test/channel"), ClientRequestError);
  assert.throws(() => normalizeTikTokProfileUrl("https://example.test/profile"), ClientRequestError);
  assert.throws(() => normalizeTikTokVideoUrl("https://www.tiktok.com/@user"), ClientRequestError);

  const researchService = await readFile(new URL("../app/server/research-service.ts", import.meta.url), "utf8");
  assert.match(researchService, /if \(!query\) throw new ClientRequestError\([^;]+\);/);
  assert.match(researchService, /if \(!tracked\.length\) throw new ClientRequestError\([^;]+, 422\);/);
  const ideasService = await readFile(new URL("../app/server/ideas-service.ts", import.meta.url), "utf8");
  assert.match(ideasService, /if \(!tracked\.length\) throw new ClientRequestError\([^;]+, 422\);/);
  const platformAdapter = await readFile(new URL("../app/lib/platform-adapters.ts", import.meta.url), "utf8");
  assert.match(platformAdapter, /throw new ClientRequestError\("Utilisez une URL publique YouTube ou TikTok\."\)/);
});

test("le PATCH des alertes exige une liste valide; seule une liste vide explicite marque tout comme lu", () => {
  assert.throws(() => parseAlertReadRequest({}), ClientRequestError);
  assert.throws(() => parseAlertReadRequest({ ids: null }), ClientRequestError);
  assert.throws(() => parseAlertReadRequest({ ids: "1" }), ClientRequestError);
  assert.throws(() => parseAlertReadRequest({ ids: [1, "2"] }), ClientRequestError);
  assert.throws(() => parseAlertReadRequest({ ids: [0] }), ClientRequestError);
  assert.throws(() => parseAlertReadRequest({ ids: [Number.MAX_SAFE_INTEGER + 1] }), ClientRequestError);
  assert.throws(() => parseAlertReadRequest({ ids: Array.from({ length: 101 }, (_, index) => index + 1) }), ClientRequestError);
  assert.deepEqual(parseAlertReadRequest({ ids: [] }), []);
  assert.deepEqual(parseAlertReadRequest({ ids: [3, 3, 8] }), [3, 8]);
});

test("les sept handlers de mutation utilisent un parsing borné et le mapping HTTP partagé", async () => {
  const routes = [
    ["../app/api/research/keywords/route.ts", "Le service de recherche de mots-clés est indisponible."],
    ["../app/api/research/trends/route.ts", "Le service de recherche de tendances est indisponible."],
    ["../app/api/ideas/route.ts", "La génération d’idées est indisponible."],
    ["../app/api/studio/plan/route.ts", "La préparation du plan est indisponible."],
    ["../app/api/videos/analyze/route.ts", "L’analyse vidéo est indisponible."],
    ["../app/api/channels/route.ts", "La collecte de la chaîne est indisponible."],
    ["../app/api/alerts/route.ts", "La mise à jour des alertes est indisponible."],
  ];
  for (const [path, contextMessage] of routes) {
    const source = await readFile(new URL(path, import.meta.url), "utf8");
    assert.match(source, /readProductionJsonObject\(request\)/, `${path} doit valider le corps JSON`);
    assert.match(source, /productionFailure\(error,\s*\{\s*unavailableMessage:/, `${path} doit utiliser le mapping partagé`);
    assert.ok(source.includes(contextMessage), `${path} doit fournir un message 503 propre à l’opération`);
  }

  const videoRoute = await readFile(new URL("../app/api/videos/analyze/route.ts", import.meta.url), "utf8");
  assert.match(videoRoute, /status: 504/);
  const alertsRoute = await readFile(new URL("../app/api/alerts/route.ts", import.meta.url), "utf8");
  assert.match(alertsRoute, /parseAlertReadRequest\(body\)/);
  assert.match(alertsRoute, /markChangeEventsRead\(user\.userId, ids\)/);
});

test("le proxy de création locale applique le contrôle d’origine partagé avant l’authentification", async () => {
  const route = await readFile(new URL("../app/api/project-registry/create/route.ts", import.meta.url), "utf8");
  const originCheck = route.indexOf("assertProductionOrigin(request)");
  const authentication = route.indexOf("requireRequestUser()");
  assert.notEqual(originCheck, -1);
  assert.ok(originCheck < authentication, "l’origine doit être contrôlée avant d’authentifier et de créer");
  assert.match(route, /return productionFailure\(error\)/);
});

test("les GET alertes et idées masquent les détails internes avec un 503 contextualisé", async () => {
  const routes = [
    ["../app/api/alerts/route.ts", "La lecture des alertes est indisponible. Réessaie dans quelques instants."],
    ["../app/api/ideas/route.ts", "La lecture des idées est indisponible. Réessaie dans quelques instants."],
  ];

  for (const [path, unavailableMessage] of routes) {
    const source = await readFile(new URL(path, import.meta.url), "utf8");
    const start = source.indexOf("export async function GET");
    assert.notEqual(start, -1, `${path} doit déclarer GET`);
    const nextHandler = source.indexOf("\nexport async function ", start + 1);
    const getHandler = source.slice(start, nextHandler === -1 ? undefined : nextHandler);
    assert.match(getHandler, /return productionFailure\(error,\s*\{\s*unavailableMessage:/);
    assert.ok(getHandler.includes(unavailableMessage), `${path} doit fournir son message 503`);
    assert.doesNotMatch(getHandler, /error\.message/, `${path} ne doit pas exposer le détail interne`);

    const response = productionFailure(new Error("secret D1/provider detail"), { unavailableMessage });
    assert.equal(response.status, 503);
    assert.deepEqual(await responseBody(response), { error: unavailableMessage });
  }
});
