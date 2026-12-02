// What each sidebar place says about itself right now. Shared by every sidebar direction.
import { app, madeWhen, type Page } from "../../lib/state.svelte";
import type { IconName } from "../Icon.svelte";

export interface Place {
  page: Page | null;
  icon: IconName;
  label: string;
  reading: () => string;
  /** Not built yet: shown where it will sit, never clickable. */
  later?: string;
}

/** The main chat: what OSCAR is doing now, else when the owner last talked to it. */
export function homeReading(): string {
  if (app.busy || app.orb !== "idle") return app.narration;
  const last = app.rows.findLast((r) => r.role === "user");
  return last ? madeWhen(last.created) : "Say hello";
}

export const groups: { name: string; places: Place[] }[] = [
  {
    name: "Things",
    places: [
      { page: "made", icon: "made", label: "Made", reading: () => app.madeReading || "none yet" },
      { page: "memories", icon: "memory", label: "Memories", reading: () => (app.status?.memories ? `${app.status.memories}` : "none yet") },
    ],
  },
  {
    name: "Help",
    places: [
      { page: null, icon: "people", label: "Moons", reading: () => "11a", later: "Moons arrive in Slice 11a" },
      { page: "automations", icon: "clock", label: "Automations", reading: () => app.automationsReading || "none yet" },
    ],
  },
  {
    name: "Reach",
    places: [{ page: "orbit", icon: "orbit", label: "Orbit", reading: () => (app.tools.ready ? `${app.tools.ready} in reach` : "nothing yet") }],
  },
];

export function go(page: Page, project: number | null = null) {
  app.page = page;
  if (page === "conversation") app.project = project;
}
export const here = (page: Page, project: number | null = null) => app.page === page && (page !== "conversation" || app.project === project);
