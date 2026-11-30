<!--
  The one Connect card a turn can wait on: why OSCAR wants the account, Connect or Not now.
  The answer continues on its own once the account is connected or declined.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import GoogleClient from "./settings/GoogleClient.svelte";

  let { offer }: { offer: { turn: number; account: string; label: string; reason: string; ready: boolean } } = $props();
  let client = $state(false);
  let ready = $state(false);
  let problem = $state("");
  let busy = $state(false);
  const waiting = $derived(app.signIn?.state === "waiting" && app.signIn.id === offer.account);
  const failed = $derived(app.signIn?.state === "failed" && app.signIn.id === offer.account ? app.signIn.problem : "");

  async function connect() {
    if (busy || waiting) return;
    problem = "";
    client = false;
    if (!offer.ready && !ready) return void (client = true);
    busy = true;
    try {
      await app.call("connectAccount", { kind: "google" });
    } catch (e) {
      problem = (e as Error).message;
    }
    busy = false;
  }
  const decline = () => app.call("declineConnect", offer.turn).catch(() => {});
</script>

<div class="card" role="group" aria-label="Connect {offer.label}">
  <p class="why"><b>Connect {offer.label}?</b> {offer.reason}</p>
  {#if client}
    <GoogleClient done={() => ((ready = true), void connect())} cancel={() => (client = false)} />
  {:else if waiting}
    <p class="row"><span class="wait"><i aria-hidden="true"></i>Waiting for you in the browser…</span>
      {#if app.signIn?.url}<button class="link" onclick={() => app.openLink(app.signIn?.url ?? "")}>Open it again</button>{/if}
      <button class="link" onclick={() => app.call("cancelSignIn", null).catch((e) => (problem = (e as Error).message))}>Cancel</button></p>
  {:else}
    {#if failed || problem}<p class="bad">{failed || problem}</p>{/if}
    <p class="row"><button class="btn primary" disabled={busy} onclick={connect}>{failed ? "Try again" : "Connect"}</button><button class="btn" onclick={decline}>Not now</button>
      <span class="quiet">Reads Gmail and Calendar. In Drive, only files OSCAR makes.</span></p>
  {/if}
</div>

<style>
  .card { margin: 4px 0 18px; padding: 14px 16px; border-radius: 14px; background: var(--raised); box-shadow: var(--shadow), 0 0 0 1px var(--rule); animation: rise var(--fast) var(--ease); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  .why { margin: 0 0 10px; font-size: 14.5px; color: var(--ink-2); }
  .why b { font-weight: 400; color: var(--ink); }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin: 0; }
  .quiet { font-size: 12.5px; color: var(--ink-3); }
  .bad { margin: 0 0 8px; color: var(--accent); font-size: 13px; }
  /* Chat has no Settings shell, so the card carries its own buttons and fields. */
  .card :global(.btn) { display: inline-flex; align-items: center; height: 30px; padding: 0 12px; border-radius: 8px; font-size: 13px; border: 1px solid var(--rule-2); color: var(--ink-2); white-space: nowrap; transition: background var(--fast) var(--ease); }
  .card :global(.btn:hover) { background: var(--hover); color: var(--ink); }
  .card :global(.btn.primary) { background: var(--ink); color: var(--paper); border-color: transparent; }
  .card :global(.btn:disabled) { opacity: .5; cursor: default; }
  .card :global(.field) { width: 100%; padding: 8px 12px; border: 1px solid var(--rule-2); border-radius: 10px; background: var(--paper); font-size: 14px; outline: none; }
  .card :global(.field:focus) { border-color: var(--accent-fill); }
  .link { color: var(--ink-3); font-size: 13px; text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .wait { font-size: 13.5px; color: var(--ink-2); display: inline-flex; align-items: center; gap: 8px; }
  .wait i { width: 7px; height: 7px; border-radius: 50%; background: var(--warn); animation: pulse 1.2s ease-in-out infinite alternate; }
  @keyframes pulse { to { opacity: 0.35; } }
  @media (prefers-reduced-motion: reduce) { .card, .wait i { animation: none; } }
</style>
