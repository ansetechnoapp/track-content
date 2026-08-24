import assert from "node:assert/strict";
import test from "node:test";
import { contentLibraryChannels, contentLibrarySeedCount, getLibrarySeeds } from "../app/features/ideas/content-library.ts";

test("ships a balanced library separated by editorial line", () => {
  const ideas = getLibrarySeeds();
  assert.equal(contentLibraryChannels.length, 5);
  assert.equal(contentLibrarySeedCount, 60);
  assert.equal(ideas.length, 60);
  for (const channel of contentLibraryChannels) {
    const channelIdeas = ideas.filter((idea) => idea.channelKey === channel.key);
    assert.equal(channelIdeas.length, 12);
    assert.equal(channelIdeas.filter((idea) => idea.contentRole === "cœur").length, 4);
    assert.equal(channelIdeas.filter((idea) => idea.contentRole === "adjacent").length, 4);
    assert.equal(channelIdeas.filter((idea) => idea.contentRole === "expérimentation").length, 4);
    assert.ok(channel.coreContent.length > 0);
    assert.ok(channel.compatibleContent.length > 0);
    assert.ok(channel.avoidContent.length > 0);
  }
});

test("keeps the coding and developer motivation ideas in the same channel", () => {
  const ideas = getLibrarySeeds().filter((idea) => idea.channelKey === "code-lab");
  assert.ok(ideas.some((idea) => idea.title.includes("application") && idea.contentRole === "cœur"));
  assert.ok(ideas.some((idea) => idea.title.includes("Reprendre le code") && idea.contentRole === "expérimentation"));
  assert.ok(ideas.every((idea) => idea.nicheId === "code-maths"));
});
