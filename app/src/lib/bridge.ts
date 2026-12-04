// One door to OSCAR. Inside the desktop window it is the Rust core; in a plain browser
// (development, screenshots) it is a mock that behaves like the core.
import type { ActionName, Actions, OscarEvent } from "./types";
import type { Act, Look } from "./quick.svelte";

export interface Bridge {
  call<A extends ActionName>(action: A, arg: Actions[A][0]): Promise<Actions[A][1]>;
  listen(callback: (event: OscarEvent) => void): () => void;
  openLink(url: string): void;
  /** Launch at login: reads it, or sets it when `enabled` is given. */
  autostart(enabled?: boolean): Promise<boolean>;
  /** Saves a file into Downloads and shows it; returns where it went. */
  download(name: string, content: string): Promise<string>;
  /** Windows' own folder picker; null when cancelled. */
  pickFolder(): Promise<string | null>;
  /** A made file: open it in its app, show it in Explorer, or save a copy; returns the path. */
  artifactFile(artifact: number, version: number, file: string, how: "open" | "reveal" | "save"): Promise<string>;
  /** Opens one of OSCAR's places in Explorer. */
  openPlace(which: "folder" | "box" | "insides"): Promise<void>;
  /** The side panel's browser, a real webview laid over the panel; null outside the desktop app. */
  browser: PanelBrowser | null;
  /** The floating Orb: shows or hides its window; returns whether it is up. */
  floatOrb(on: boolean): Promise<boolean>;
  /** Sends the quick controls' state to the floating Orb and the tray, so all three agree. */
  sendLook(look: Look): void;
  /** The floating Orb or the tray asked for a quick control; the main window does it. */
  onQuick(callback: (act: Act) => void): void;
  /** Brings OSCAR's window forward. */
  showWindow(): Promise<void>;
  quit(): Promise<void>;
}

export type Box = { x: number; y: number; w: number; h: number };
export type PageState = { url: string; title: string; loading: boolean; error: string };
export type ReadPage = { url: string; title: string; text: string; cut: boolean };
export interface PanelBrowser {
  open(url: string, at: Box): Promise<void>;
  place(at: Box, shown: boolean): Promise<void>;
  go(to: "back" | "forward" | "reload" | "stop"): Promise<void>;
  /** The open page's text, read now because the owner asked. */
  read(): Promise<ReadPage>;
  listen(callback: (state: PageState) => void): () => void;
}

const inDesktop = "__TAURI_INTERNALS__" in window;

async function desktop(): Promise<Bridge> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const callbacks = new Set<(event: OscarEvent) => void>();
  await listen<OscarEvent>("oscar:event", (e) => callbacks.forEach((c) => c(e.payload)));
  const pages = new Set<(state: PageState) => void>();
  await listen<PageState>("oscar:browser", (e) => pages.forEach((c) => c(e.payload)));
  // The floating Orb says hello when it opens; it gets the state right away, not on the next change.
  const { emitTo } = await import("@tauri-apps/api/event");
  let look: Look | null = null;
  const toOrb = () => void (look && emitTo("orb", "oscar:orb", look).catch(() => {}));
  await listen("oscar:orb-hello", toOrb);
  const quick = new Set<(act: Act) => void>();
  await listen<Act>("oscar:quick", (e) => quick.forEach((c) => c(e.payload)));
  const said = (fallback: string) => (error: unknown) => {
    throw new Error(typeof error === "string" ? error : fallback);
  };
  return {
    async call(action, arg) {
      try {
        return await invoke("oscar", { action, arg: arg ?? null });
      } catch (error) {
        throw new Error(typeof error === "string" ? error : "OSCAR could not complete this request.");
      }
    },
    listen(callback) {
      callbacks.add(callback);
      return () => callbacks.delete(callback);
    },
    openLink(url) {
      void invoke("open_link", { url });
    },
    async autostart(enabled) {
      return await invoke<boolean>("autostart", { enabled: enabled ?? null });
    },
    async download(name, content) {
      return await invoke<string>("save_download", { name, content });
    },
    async pickFolder() {
      return await invoke<string | null>("pick_folder");
    },
    async artifactFile(artifact, version, file, how) {
      try {
        return await invoke<string>("artifact_file", { artifact, version, file, how });
      } catch (error) {
        throw new Error(typeof error === "string" ? error : "OSCAR could not reach that file.");
      }
    },
    async openPlace(which) {
      try {
        await invoke("open_place", { which });
      } catch (error) {
        throw new Error(typeof error === "string" ? error : "Could not open it in Explorer.");
      }
    },
    floatOrb: (on) => invoke<boolean>("float_orb", { on }).catch((e) => (console.error("floating Orb:", e), false)),
    sendLook(next) {
      look = next;
      toOrb();
      void invoke("tray_sync", { mic: next.mic, access: next.access, quiet: next.quiet !== "", model: next.model }).catch(() => {});
    },
    onQuick: (callback) => void quick.add(callback),
    showWindow: () => invoke<void>("orb_click"),
    quit: () => invoke<void>("quit"),
    browser: {
      open: (url, at) => invoke<void>("browser_open", { url, ...at }).catch(said("That page couldn't be opened.")),
      place: (at, shown) => invoke<void>("browser_place", { ...at, shown }).catch(() => {}),
      go: (to) => invoke<void>("browser_go", { to }).catch(() => {}),
      read: () => invoke<ReadPage>("browser_read").catch(said("The page couldn't be read.")),
      listen(callback) {
        pages.add(callback);
        return () => pages.delete(callback);
      },
    },
  };
}

// The mock exists only in development builds; a release contains the real bridge alone.
export const bridge: Promise<Bridge> = inDesktop
  ? desktop()
  : import.meta.env.DEV
    ? import("./mock").then((m) => m.mock())
    : Promise.reject(new Error("OSCAR runs inside its desktop window."));
