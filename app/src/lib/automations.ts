// Automations in plain words: when they run, what they may change, and how a run ended.
import type { Automation, Draft, Run, Trigger } from "./types";
import { utc } from "./state.svelte";

const days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const pad = (n: string) => n.padStart(2, "0");

/** Common cron patterns read aloud; anything else is shown as written. */
export function cronWords(cron: string): string | null {
  const f = cron.trim().split(/\s+/);
  if (f.length !== 5) return null;
  const [min, hour, dom, mon, dow] = f as [string, string, string, string, string];
  if (!/^\d+$/.test(min)) {
    const every = min.match(/^\*\/(\d+)$/);
    return every?.[1] && hour === "*" && dom === "*" && mon === "*" && dow === "*" ? `Every ${every[1]} minutes` : null;
  }
  if (hour === "*" && dom === "*" && mon === "*" && dow === "*") return `Every hour at :${pad(min)}`;
  if (!/^\d+$/.test(hour) || mon !== "*") return null;
  const at = `${pad(hour)}:${pad(min)}`;
  if (dom === "*" && dow === "*") return `Every day at ${at}`;
  if (dom === "*" && dow === "1-5") return `Weekdays at ${at}`;
  if (dom === "*" && /^[0-6]$/.test(dow)) return `Every ${days[Number(dow)]} at ${at}`;
  if (/^\d+$/.test(dom) && dow === "*") return `On day ${dom} of each month at ${at}`;
  return null;
}

export function when(t: Trigger): string {
  switch (t.kind) {
    case "reminder": {
      const d = new Date(t.at);
      return isNaN(+d) ? `Once, at ${t.at}` : `Once, ${d.toLocaleString(undefined, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}`;
    }
    case "schedule":
      return cronWords(t.cron) ?? `On the pattern ${t.cron}`;
    case "files":
      return `When files change in ${t.folder}`;
    case "poll": {
      const s = t.source;
      const what = s.kind === "url" ? s.url : s.kind === "search" ? `a search for “${s.query}”` : s.tool;
      return `When ${what} changes, checked every ${t.everyMinutes} min`;
    }
  }
}
export const kindLabel: Record<Trigger["kind"], string> = { reminder: "Reminder", schedule: "Schedule", files: "Folder watch", poll: "Watch" };

/** When it runs next; `long` adds the time to a date that isn't today. */
export function nextLabel(a: Automation, running?: number, long = false): string {
  if (running) return "running now";
  if (a.state === "paused") return "paused";
  if (!a.nextRun) return a.trigger.kind === "files" ? "watching" : a.trigger.kind === "reminder" ? "done" : "";
  const d = utc(a.nextRun);
  const today = d.toDateString() === new Date().toDateString();
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  if (today) return time;
  const date = d.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" });
  return long ? `${date}, ${time}` : date;
}

/** A tool scope as a person would say it: "write_file on filesystem". */
export function toolWords(scope: string): string {
  const m = scope.match(/^mcp__(.+?)__(.+)$/);
  if (m) return `${m[2]} on ${m[1]}`;
  if (scope.startsWith("server:")) return `anything on ${scope.slice(7)}`;
  return scope;
}

export const statusWords: Record<Run["status"], string> = {
  running: "Running", waiting: "Waiting for you", done: "Done", failed: "Failed", stopped: "Stopped", limit: "Hit a limit", skipped: "Skipped", missed: "Missed",
};
export const causeWords: Record<string, string> = { schedule: "on schedule", manual: "run by you", change: "after a change", missed: "after a missed time", retry: "retry" };

export const seconds = (ms: number) => (ms < 1000 ? `${ms} ms` : ms < 60000 ? `${(ms / 1000).toFixed(1)} s` : `${Math.round(ms / 60000)} min`);

export function blank(zone: string): Draft {
  return {
    name: "", instructions: "", trigger: { kind: "schedule", cron: "0 8 * * *" }, zone, grants: [],
    budget: { steps: 4, seconds: 120, tokens: 40000, cost: 0, runsPerDay: 24 }, notify: "always", missed: "once",
  };
}

/** The two shelves on the overview. */
export const shelf = (t: Trigger) => (t.kind === "schedule" || t.kind === "reminder" ? "On a schedule" : "When something changes");
/** Whether a trigger keeps times, so OSCAR being closed would make it miss them. */
export const timed = (t: Trigger) => t.kind === "schedule" || t.kind === "reminder";

export const notifyWords: Record<Draft["notify"], string> = { always: "tells you after each run", problems: "tells you only when something goes wrong", never: "keeps the results here, quietly" };
export const nextNotify: Record<Draft["notify"], Draft["notify"]> = { always: "problems", problems: "never", never: "always" };

/** A draft read back as one sentence, in parts the owner can tap. */
export function sentence(d: Draft): { when: string; what: string; tell: string } {
  const w = when(d.trigger);
  const what = d.instructions.trim().replace(/[.\s]+$/, "");
  return { when: w.charAt(0).toLowerCase() + w.slice(1), what: what.charAt(0).toLowerCase() + what.slice(1), tell: notifyWords[d.notify] };
}

/** How the last run went, honestly: a missed time says why it was missed. */
export function lastWords(a: Automation): string {
  if (a.state === "paused") return a.reason || "Paused";
  const r = a.lastRun;
  if (!r) return "No runs yet";
  if (r.status === "missed") return "Missed, OSCAR was off";
  const at = utc(r.started).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  if (r.status === "done") return a.trigger.kind === "poll" && !r.output.trim() ? `No change at ${at}` : `Done at ${at}`;
  return statusWords[r.status];
}
