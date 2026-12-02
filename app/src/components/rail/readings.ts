// What each sidebar place says about itself right now.
import { app, utc, type Page } from "../../lib/state.svelte";
import type { IconName } from "../Icon.svelte";
import type { Chat, Project } from "../../lib/types";
import type { MenuRow } from "./RowMenu.svelte";

export interface Place {
  page: Page | null;
  icon: IconName;
  label: string;
  reading: () => string;
  /** Not built yet: shown where it will sit, never clickable. */
  later?: string;
}

/** A short when: the time today, "Yesterday", else the day. */
export function talkWhen(stamp: string, now = new Date()): string {
  const d = utc(stamp);
  const days = Math.round((new Date(now.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 864e5);
  if (days === 0) return d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
  if (days === 1) return "Yesterday";
  return d.toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

/** The main chat: what OSCAR is doing now, else when the owner last talked to it. */
export function homeReading(): string {
  if (app.busy && (app.streamChat ?? app.chat) === 0) return app.narration;
  const last = app.chat === 0 ? app.rows.findLast((r) => r.role === "user") : undefined;
  return last ? talkWhen(last.created) : app.chat === 0 ? "Say hello" : "Home";
}

/** A project's one live reading: working, a reply waiting, else when it was last used. */
export function projectReading(p: Project): string {
  if (app.streamProject === p.id && app.busy) return "working…";
  if (p.unread) return "new reply";
  return p.last ? talkWhen(p.last) : "new";
}
/** Something is happening in it: its moon pulses. */
export const lively = (p: Project) => p.unread || (app.streamProject === p.id && app.busy);
export const tint = (p: Project) => `var(--p${p.color})`;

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

export function goHome() {
  app.openChat(0);
}
export const atHome = () => app.page === "conversation" && app.chat === 0;
export const inProject = (id: number) => app.page === "conversation" && app.project === id;

/** A chat's name: its title, else its first words. */
export const chatTitle = (c: Chat | undefined) => c?.title || c?.first?.split("\n")[0] || "New chat";

/** What can be done with a chat: from a right-click in the sidebar or the header's ⋯. */
export function chatMenu(c: Chat, rename: () => void): MenuRow[] {
  return [
    { label: "Rename chat", run: rename },
    {
      label: "Move to",
      sub: app.projects.filter((p) => p.id !== c.project).map((p) => ({ label: p.name, color: tint(p), run: () => app.projectsDo("moveChat", { chat: c.id, project: p.id }) })),
    },
    { label: "Archive chat", run: () => app.projectsDo("archiveChat", { id: c.id }) },
  ];
}
export function projectMenu(p: Project, rename: () => void): MenuRow[] {
  return [
    { label: "New chat", run: () => app.projectsDo("newChat", p.id) },
    { label: "Rename project", run: rename, rule: true },
    { label: "Archive project", run: () => app.projectsDo("archiveProject", { id: p.id }) },
  ];
}
