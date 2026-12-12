import { describe, expect, it } from "vitest";
import { advertises, pilotFiles, pilotTools } from "@/features/connection/methods";

const ALL_PILOT = [
  "pilot.profile",
  "pilot.update",
  "pilot.reset",
  "pilot.delete",
  "pilot.create",
  "pilot.file",
  "pilot.saveFile",
  "pilot.document",
];

describe("what the desktop advertises", () => {
  it("shows every Pilot control when the desktop takes all of them", () => {
    const catalog = { methods: ALL_PILOT };
    expect(pilotTools(catalog)).toBe(true);
    expect(pilotFiles(catalog)).toBe(true);
    expect(advertises(catalog, "pilot.document")).toBe(true);
  });

  it("hides a set of controls when the desktop takes only part of it", () => {
    const catalog = { methods: ["pilot.profile", "pilot.update", "pilot.file"] };
    expect(pilotTools(catalog)).toBe(false);
    expect(pilotFiles(catalog)).toBe(false);
    expect(advertises(catalog, "pilot.document")).toBe(false);
    expect(pilotTools({ methods: ALL_PILOT.filter((m) => m !== "pilot.create") })).toBe(false);
  });

  it("hides them all for a desktop that sends no list", () => {
    expect(pilotTools({})).toBe(false);
    expect(pilotFiles({})).toBe(false);
    expect(advertises({}, "session.answerQuestion")).toBe(false);
  });
});
