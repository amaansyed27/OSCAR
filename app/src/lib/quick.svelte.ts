// OSCAR's quick controls: one picture of the state and one way to change it, shared by the
// floating Orb, the tray menu and Settings → Companion. The main window owns both; the Orb's
// window and the tray only send what the owner chose.
import type { InitiativeKind, MicMode, PermissionMode } from "./types";
import type { IconName } from "../components/Icon.svelte";

export type Quiet = "hour" | "tomorrow" | "off";
export type Auto = "auto:free" | "auto:efficient" | "auto:super";
export interface Look {
  face: string;
  theme: string;
  mic: MicMode;
  access: PermissionMode;
  /** Speaking first is hushed for every kind: until when (null for good), or "" when not. */
  quiet: string | null | "";
  model: string;
  busy: boolean;
  /** The reply to the last quick ask, as far as it has come. */
  reply: string;
  asking: boolean;
  shape: string;
}
export type Act =
  | { do: "mic"; value: MicMode }
  | { do: "access"; value: PermissionMode }
  | { do: "quiet"; value: Quiet }
  | { do: "model"; value: Auto }
  | { do: "ask"; value: string }
  | { do: "open" | "prefs" | "hide" | "show" | "quit" };

type Choice<T> = { id: T; label: string; short: string; icon: IconName };
export const MIC: Choice<MicMode>[] = [
  { id: "wake", label: "Wake word", short: "Wake", icon: "wake" },
  { id: "listen", label: "Always listening", short: "Listen", icon: "ear" },
  { id: "push", label: "Push to talk", short: "Push", icon: "mic" },
  { id: "off", label: "Mic off", short: "Off", icon: "mic-off" },
];
export const ACCESS: Choice<PermissionMode>[] = [
  { id: "ask", label: "Ask every time", short: "Ask", icon: "eye" },
  { id: "secure", label: "Ask for changes", short: "Changes", icon: "hand" },
  { id: "full", label: "Full access", short: "Full", icon: "alert" },
];
export const QUIET: Choice<Quiet>[] = [
  { id: "hour", label: "Quiet for an hour", short: "1 hour", icon: "moon" },
  { id: "tomorrow", label: "Quiet till tomorrow", short: "Tomorrow", icon: "moon" },
  { id: "off", label: "May speak first", short: "Off", icon: "bell-off" },
];
export const AUTOS: Choice<Auto>[] = [
  { id: "auto:free", label: "Auto Free", short: "Free", icon: "spark" },
  { id: "auto:efficient", label: "Auto Efficient", short: "Efficient", icon: "spark" },
  { id: "auto:super", label: "Auto Super", short: "Super", icon: "spark" },
];
/** Said wherever a mic mode is chosen: voice is not built yet and nothing listens. */
export const VOICE_LATER = "Voice arrives with Voice. Nothing listens yet.";

const KINDS: InitiativeKind[] = ["follow-up", "rhythm", "done"];
export const mic = (m: MicMode) => MIC.find((x) => x.id === m) ?? MIC[3]!;
export const access = (m: PermissionMode) => ACCESS.find((x) => x.id === m) ?? ACCESS[1]!;
export function quietWords(q: Look["quiet"]): string {
  if (q === "") return "May speak first";
  if (q === null) return "Quiet for good";
  const t = new Date(q);
  const today = new Date().toDateString() === t.toDateString();
  return `Quiet till ${today ? t.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }) : "tomorrow"}`;
}
export const autoShort = (model: string) => AUTOS.find((a) => a.id === model)?.short ?? "";

/** Every kind's hush, folded into one reading: quiet only when all of them are hushed. */
export function quietFrom(hushes: [InitiativeKind, string | null][]): Look["quiet"] {
  const map = new Map(hushes);
  if (!KINDS.every((k) => map.has(k))) return "";
  const untils = KINDS.map((k) => map.get(k) ?? null);
  if (untils.some((u) => u === null)) return null;
  return untils.sort()[0]!;
}
export const quietKinds = KINDS;
