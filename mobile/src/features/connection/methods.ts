/**
 * Every method the phone sends the desktop. `crates/gespan-core/tests/
 * mobile_contract.rs` reads these two lists and checks them against what the
 * desktop accepts, so keep each a plain list of string literals.
 */

/** Methods the phone calls whenever it needs them. */
export const MOBILE_METHODS = [
  "device.enroll",
  "device.leave",
  "device.push",
  "workspace.list",
  "sessions.list",
  "conversation.read",
  "conversation.older",
  "conversation.watch",
  "conversation.send",
  "models.list",
  "accounts.usage",
  "session.start",
  "session.configure",
  "session.cancel",
  "session.rename",
  "session.delete",
  "session.archive",
  "project.changes",
  "project.worktrees",
  "project.files",
  "project.file",
  "project.search",
  "project.fileHighlight",
  "project.git",
  "project.gitAction",
] as const;

/** Methods the phone calls only when the desktop lists them in its
 *  catalog's `methods`; until then it hides what would call them. */
export const ADVERTISED_METHODS = [
  "session.answerQuestion",
  "session.keepQuestionOpen",
  "session.resumeUsage",
  "session.resumeUsageAtReset",
  "pilot.create",
  "pilot.update",
  "pilot.profile",
  "pilot.reset",
  "pilot.delete",
  "pilot.file",
  "pilot.saveFile",
  "pilot.document",
] as const;

export type AdvertisedMethod = (typeof ADVERTISED_METHODS)[number];
export type MobileMethod = (typeof MOBILE_METHODS)[number] | AdvertisedMethod;

/** Whether the desktop says it answers `method`. A desktop that sends no
 *  list answers none of them. */
export function advertises(
  catalog: { methods?: readonly string[] },
  method: AdvertisedMethod,
): boolean {
  return catalog.methods?.includes(method) === true;
}

type Advertising = { methods?: readonly string[] };
const PILOT_TOOLS: AdvertisedMethod[] = [
  "pilot.profile",
  "pilot.update",
  "pilot.reset",
  "pilot.delete",
  "pilot.create",
];

/** The desktop shows and changes a Pilot's profile, resets or deletes it,
 *  and makes new ones: all of them, or the phone shows none. */
export function pilotTools(catalog: Advertising): boolean {
  return PILOT_TOOLS.every((method) => advertises(catalog, method));
}

/** The desktop reads and saves a Pilot's soul and memory for the phone. */
export function pilotFiles(catalog: Advertising): boolean {
  return advertises(catalog, "pilot.file") && advertises(catalog, "pilot.saveFile");
}
