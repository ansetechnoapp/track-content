import assert from "node:assert/strict";
import test from "node:test";
import { isChatGPTUserAllowed, isLocalDevelopmentRequest } from "../app/server/chatgpt-auth-policy.ts";

test("isLocalDevelopmentRequest requires NODE_ENV=development, ENABLE_LOCAL_DEV_AUTH=1, and loopback host", () => {
  const previousNodeEnv = process.env.NODE_ENV;
  const previousEnable = process.env.ENABLE_LOCAL_DEV_AUTH;
  try {
    const loopbackHeaders = new Headers({ host: "localhost:3100" });

    process.env.NODE_ENV = "production";
    process.env.ENABLE_LOCAL_DEV_AUTH = "1";
    assert.equal(isLocalDevelopmentRequest(loopbackHeaders), false);

    process.env.NODE_ENV = "development";
    delete process.env.ENABLE_LOCAL_DEV_AUTH;
    assert.equal(isLocalDevelopmentRequest(loopbackHeaders), false);

    process.env.ENABLE_LOCAL_DEV_AUTH = "1";
    assert.equal(isLocalDevelopmentRequest(loopbackHeaders), true);
    assert.equal(isLocalDevelopmentRequest(new Headers({ host: "example.com" })), false);
    assert.equal(
      isLocalDevelopmentRequest(new Headers({ host: "localhost:3100", "x-forwarded-for": "203.0.113.10" })),
      false,
    );
  } finally {
    process.env.NODE_ENV = previousNodeEnv;
    process.env.ENABLE_LOCAL_DEV_AUTH = previousEnable;
  }
});

test("isChatGPTUserAllowed enforces ALLOWED_USER_EMAILS and ALLOWED_USER_IDS", () => {
  const previousEmails = process.env.ALLOWED_USER_EMAILS;
  const previousIds = process.env.ALLOWED_USER_IDS;
  try {
    process.env.ALLOWED_USER_EMAILS = "owner@example.com";
    process.env.ALLOWED_USER_IDS = "user-123";

    assert.equal(
      isChatGPTUserAllowed({ userId: "forged-id", email: "attacker@evil.invalid", displayName: "Attacker", fullName: null }),
      false,
    );
    assert.equal(
      isChatGPTUserAllowed({ userId: "other-id", email: "OWNER@example.com", displayName: "Owner", fullName: null }),
      true,
    );
    assert.equal(
      isChatGPTUserAllowed({ userId: "user-123", email: "other@example.com", displayName: "User", fullName: null }),
      true,
    );
  } finally {
    process.env.ALLOWED_USER_EMAILS = previousEmails;
    process.env.ALLOWED_USER_IDS = previousIds;
  }
});
