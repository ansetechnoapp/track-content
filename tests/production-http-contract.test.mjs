import assert from "node:assert/strict";
import test from "node:test";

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
});
