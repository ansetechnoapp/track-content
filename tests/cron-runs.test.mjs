import assert from "node:assert/strict";
import test from "node:test";
import { isPlatformDegradedFromRuns } from "../app/lib/cron-runs.ts";

test("isPlatformDegradedFromRuns flags two consecutive runs with channels checked and zero items ingested", () => {
  assert.equal(
    isPlatformDegradedFromRuns(
      [
        { platform: "youtube", channelsChecked: 4, itemsIngested: 0 },
        { platform: "youtube", channelsChecked: 4, itemsIngested: 0 },
      ],
      "youtube",
    ),
    true,
  );

  assert.equal(
    isPlatformDegradedFromRuns(
      [
        { platform: "youtube", channelsChecked: 4, itemsIngested: 0 },
        { platform: "youtube", channelsChecked: 4, itemsIngested: 3 },
      ],
      "youtube",
    ),
    false,
  );

  assert.equal(
    isPlatformDegradedFromRuns(
      [
        { platform: "youtube", channelsChecked: 0, itemsIngested: 0 },
        { platform: "youtube", channelsChecked: 0, itemsIngested: 0 },
      ],
      "youtube",
    ),
    false,
  );
});
