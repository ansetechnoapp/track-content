import assert from "node:assert/strict";
import test from "node:test";
import { isMemoryD1FallbackAllowed, resolveOptionalD1Database } from "../app/server/d1-runtime.ts";

test("resolveOptionalD1Database refuses silent memory fallback in production", async () => {
  const previousNodeEnv = process.env.NODE_ENV;
  const previousAllow = process.env.ALLOW_MEMORY_D1_FALLBACK;
  try {
    process.env.NODE_ENV = "production";
    process.env.ALLOW_MEMORY_D1_FALLBACK = "1";
    assert.equal(isMemoryD1FallbackAllowed(), false);
    await assert.rejects(
      () => resolveOptionalD1Database(),
      /D1 binding missing/,
    );
  } finally {
    process.env.NODE_ENV = previousNodeEnv;
    process.env.ALLOW_MEMORY_D1_FALLBACK = previousAllow;
  }
});

test("resolveOptionalD1Database requires ALLOW_MEMORY_D1_FALLBACK=1 in dev", async () => {
  const previousNodeEnv = process.env.NODE_ENV;
  const previousAllow = process.env.ALLOW_MEMORY_D1_FALLBACK;
  try {
    process.env.NODE_ENV = "development";
    delete process.env.ALLOW_MEMORY_D1_FALLBACK;
    assert.equal(isMemoryD1FallbackAllowed(), false);
    await assert.rejects(
      () => resolveOptionalD1Database(),
      /D1 binding missing/,
    );

    process.env.ALLOW_MEMORY_D1_FALLBACK = "1";
    assert.equal(isMemoryD1FallbackAllowed(), true);
    assert.equal(await resolveOptionalD1Database(), undefined);
  } finally {
    process.env.NODE_ENV = previousNodeEnv;
    process.env.ALLOW_MEMORY_D1_FALLBACK = previousAllow;
  }
});
