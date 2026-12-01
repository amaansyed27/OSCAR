// One door to OSCAR. Inside the desktop window it is the Rust core; in a plain browser
// (development, screenshots) it is a mock that behaves like the core.
import type { ActionName, Actions, OscarEvent } from "./types";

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
}

const inDesktop = "__TAURI_INTERNALS__" in window;

async function desktop(): Promise<Bridge> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const callbacks = new Set<(event: OscarEvent) => void>();
  await listen<OscarEvent>("oscar:event", (e) => callbacks.forEach((c) => c(e.payload)));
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
  };
}

// The mock exists only in development builds; a release contains the real bridge alone.
export const bridge: Promise<Bridge> = inDesktop
  ? desktop()
  : import.meta.env.DEV
    ? import("./mock").then((m) => m.mock())
    : Promise.reject(new Error("OSCAR runs inside its desktop window."));
