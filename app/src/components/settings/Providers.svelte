<!--
  Providers and keys. Connected providers show each key's health, where it came from, and
  whether it is on a free account. Others fold away under "Add a provider".
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { privacy } from "../../lib/models";
  import type { CredentialSummary, Provider } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";

  const FREE_TIERS = ["groq", "gemini", "nvidia", "openrouter", "ollama", "tavily"];
  const rank = (id: string) => (FREE_TIERS.includes(id) ? FREE_TIERS.indexOf(id) : FREE_TIERS.length);
  const connected = $derived(app.providers.filter((p) => p.credentials.length));
  const others = $derived(
    app.providers
      .filter((p) => !p.credentials.length)
      .sort((a, b) => rank(a.id) - rank(b.id) || a.name.localeCompare(b.name)),
  );
  const envKeys = $derived(app.providers.flatMap((p) => p.credentials).filter((c) => c.source.startsWith("env")));
  const allFree = $derived(envKeys.length > 0 && envKeys.every((c) => c.free_account));
  let adding = $state<string | null>(null);
  let secret = $state("");
  let nickname = $state("");
  let saving = $state(false);
  let message = $state<{ provider: string; text: string; ok: boolean } | null>(null);
  let showOthers = $state(false);
  let checking = $state<string | null>(null);
  async function checkNow(provider: string) {
    checking = provider;
    try {
      await app.call("checkModels", { provider });
      await app.refresh();
      const ok = app.models.filter((m) => m.provider === provider && m.verified).length;
      message = { provider, ok: ok > 0, text: ok ? `${ok} models answered. You can start talking.` : "No model answered yet. Try again in a minute, or check the key." };
    } catch (e) {
      message = { provider, ok: false, text: (e as Error).message };
    } finally {
      checking = null;
      app.checking = null;
    }
  }

  async function act(change: { id: string; enabled?: boolean; remove?: boolean; free_account?: boolean }) {
    await app.call("credentialAction", change).catch((e) => (message = { provider: "", text: (e as Error).message, ok: false }));
    await app.refresh();
  }
  async function save(p: Provider) {
    saving = true;
    try {
      await app.call("saveCredential", { provider: p.id, secret: secret.trim(), nickname: nickname.trim() || undefined });
      secret = "";
      nickname = "";
      adding = null;
      const found = p.kind === "inference" ? await app.call("discoverModels", { provider: p.id }).catch(() => null) : null;
      message = { provider: p.id, ok: true, text: found ? `Saved. ${found.models} models found. Check which ones answer on this key:` : "Saved." };
      await app.refresh();
    } catch (e) {
      message = { provider: p.id, ok: false, text: (e as Error).message };
    } finally {
      saving = false;
    }
  }
  function health(c: CredentialSummary): { tone: "ok" | "off" | "wait" | "bad" | "new"; text: string } {
    const now = Date.now() / 1000;
    if (!c.enabled) return { tone: "off", text: "Off" };
    if (c.cooldown_until > now + 86400) return { tone: "bad", text: c.last_error ?? "Refused by the provider" };
    if (c.cooldown_until > now) return { tone: "wait", text: `Resting until ${new Date(c.cooldown_until * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}` };
    if (c.last_error) return { tone: "bad", text: c.last_error };
    if (c.last_success || c.last_check_status === "works") return { tone: "ok", text: "Works" };
    return { tone: "new", text: "Not used yet" };
  }
  const slot = (c: CredentialSummary) => c.source.replace(/^environment:|^env:?/, "");
  const from = (c: CredentialSummary) => (c.source.startsWith("env") ? `.env.local${slot(c) ? ` · ${slot(c)}` : ""}` : "saved in OSCAR");
  /** Keys named after their slot read better as "Key 2". */
  const label = (c: CredentialSummary, i: number) => (c.source.startsWith("env") && (c.nickname === slot(c) || !c.nickname) ? `Key ${i + 1}` : c.nickname);
  const rule = (p: Provider) =>
    p.kind === "search"
      ? "Web search. Free searches are counted against the monthly allowance."
      : p.bills_free_accounts
        ? "Can bill a key with credit: only models priced at zero count as free."
        : "Can't bill a free account: every model is free on a free key.";
</script>

<h2>Providers and keys</h2>
<p class="lede">OSCAR talks to AI providers with your own keys. Keys stay on this computer, encrypted by Windows, and are never shown again after saving.</p>

{#if envKeys.length}
  <div class="group">
    <div class="line">
      <div class="what">
        <b>My keys are on free accounts</b>
        <span>OSCAR then never picks a model that could cost money, and can learn in the background on approved providers. Applies to the {envKeys.length} keys from .env.local.</span>
      </div>
      <Switch on={allFree} label="My keys are on free accounts" change={(v) => act({ id: "environment", free_account: v })} />
    </div>
  </div>
{/if}

{#if !connected.length}
  <div class="start">
    <b>Start with one free key.</b>
    <p>Groq is the quickest: sign in, create a key, paste it below. Google AI Studio, NVIDIA and OpenRouter also give free keys.</p>
  </div>
{/if}

{#each connected as p (p.id)}
  {@const pol = privacy(p)}
  <section class="provider">
    <div class="head">
      <h3>{p.name}</h3>
      <span class="count">{p.kind === "search" ? "search" : `${p.model_count} models`}</span>
      {#if p.docs}<button class="link" onclick={() => app.openLink(p.docs!)}>Docs</button>{/if}
    </div>
    <p class="notes">
      <span class:trains={pol.trains} class="pol" title={pol.text}>{pol.trains ? "May train on prompts" : "Doesn't train on prompts"}</span>
      <span>{rule(p)}</span>
    </p>
    <ul class="keys">
      {#each p.credentials as c, i (c.id)}
        {@const h = health(c)}
        <li>
          <span class="dot {h.tone}" aria-hidden="true"></span>
          <span class="name">{label(c, i)}<small>{from(c)}</small></span>
          <span class="state {h.tone}" title={h.text}>{h.text}</span>
          <label class="free" title="This key is on a free account">Free <Switch on={c.free_account} label="{c.nickname} is on a free account" change={(v) => act({ id: c.id, free_account: v })} /></label>
          <label class="free" title="Use this key">On <Switch on={!!c.enabled} label="Use {c.nickname}" change={(v) => act({ id: c.id, enabled: v })} /></label>
          {#if !c.source.startsWith("env")}
            <button class="icon" aria-label="Delete {c.nickname}" title="Delete this key from OSCAR" onclick={() => act({ id: c.id, remove: true })}><Icon name="clear" size={16} /></button>
          {/if}
        </li>
      {/each}
    </ul>
    {@render addForm(p)}
  </section>
{/each}

{#if others.length}
  <div class="group more">
    <button class="fold" aria-expanded={showOthers || !connected.length} onclick={() => (showOthers = !showOthers)}>
      <Icon name={showOthers || !connected.length ? "down" : "chevron"} size={16} />Add a provider <small>{others.length} more</small>
    </button>
    {#if showOthers || !connected.length}
      <ul class="others">
        {#each others as p (p.id)}
          <li>
            <div class="other">
              <span>{p.name}</span>
              {#if FREE_TIERS.includes(p.id)}<small class="tier">free tier</small>{/if}
              {#if p.kind === "search"}<small>search</small>{/if}
              <span class="push"></span>
              {#if p.docs}<button class="link" onclick={() => app.openLink(p.docs!)}>Docs</button>{/if}
              {#if adding !== p.id}<button class="btn" onclick={() => ((adding = p.id), (secret = ""))}>Add key</button>{/if}
            </div>
            {@render addForm(p)}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}

{#snippet addForm(p: Provider)}
  {#if adding === p.id}
    <form class="add" onsubmit={(e) => (e.preventDefault(), save(p))}>
      <input class="field" type="password" autocomplete="off" placeholder="Paste the {p.name} key" bind:value={secret} aria-label="{p.name} key" />
      <input class="field nick" placeholder="Name (optional)" bind:value={nickname} aria-label="Key name" />
      <button class="btn primary" disabled={saving || secret.trim().length < 8}>{saving ? "Saving…" : "Save"}</button>
      <button type="button" class="btn" onclick={() => (adding = null)}>Cancel</button>
    </form>
  {:else if p.credentials.length}
    <button class="add-more" onclick={() => ((adding = p.id), (secret = ""))}>+ Add another key</button>
  {/if}
  {#if checking === p.id}
    <p class="msg">{app.checking || "Starting the check…"}</p>
  {:else if message?.provider === p.id}
    <p class="msg" class:bad={!message.ok}>
      {message.text}
      {#if message.text.endsWith(":")}<button class="btn primary go" onclick={() => checkNow(p.id)}>Check models</button>{/if}
    </p>
  {/if}
{/snippet}

<style>
  .start { max-width: 640px; margin: 0 0 24px; padding: 16px 18px; border-radius: 12px; background: var(--accent-soft); }
  .start p { margin: 4px 0 0; color: var(--ink-2); font-size: 14px; }
  .provider { max-width: 760px; margin: 0 0 18px; padding: 16px 18px 12px; border: 1px solid var(--rule); border-radius: 14px; background: var(--raised); }
  .head { display: flex; align-items: baseline; gap: 10px; }
  h3 { margin: 0; font-weight: 400; font-size: 17px; }
  .count { font-size: 12.5px; color: var(--ink-3); }
  .link { margin-left: auto; font-size: 13px; color: var(--accent); }
  .notes { display: flex; flex-wrap: wrap; gap: 4px 14px; margin: 4px 0 10px; font-size: 12.5px; color: var(--ink-3); }
  .pol { color: var(--sage); }
  .pol.trains { color: var(--warn); }
  .keys { list-style: none; margin: 0; padding: 0; }
  .keys li { display: flex; align-items: center; gap: 12px; padding: 9px 0; border-top: 1px solid var(--rule); }
  .dot { width: 8px; height: 8px; border-radius: 50%; flex: none; background: var(--ink-4); }
  .dot.ok { background: var(--sage); }
  .dot.wait { background: var(--warn); }
  .dot.bad { background: var(--accent-fill); }
  .dot.new { background: transparent; border: 1.5px solid var(--ink-3); }
  .name { flex: 1; min-width: 0; font-size: 14px; }
  .name small { display: block; font-size: 12px; color: var(--ink-3); font-family: "DM Mono", monospace; }
  .state { font-size: 12.5px; color: var(--ink-3); max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state.bad { color: var(--accent); }
  .state.ok { color: var(--sage); }
  .free { display: inline-flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--ink-3); }
  .icon { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 8px; color: var(--ink-3); }
  .icon:hover { background: var(--hover); color: var(--accent); }
  .add { display: flex; flex-wrap: wrap; gap: 8px; padding: 10px 0 6px; }
  .add .field { flex: 2 1 260px; width: auto; }
  .add .nick { flex: 1 1 140px; }
  .add-more { margin: 6px 0 2px; font-size: 13px; color: var(--ink-3); }
  .add-more:hover { color: var(--accent); }
  .msg { margin: 6px 0 4px; font-size: 13px; color: var(--sage); }
  .msg.bad { color: var(--accent); }
  .go { margin-left: 8px; height: 30px; }
  .more { margin-top: 28px; }
  .fold { display: inline-flex; align-items: center; gap: 8px; font-size: 15px; color: var(--ink); }
  .fold small { color: var(--ink-3); font-size: 12.5px; }
  .others { list-style: none; margin: 10px 0 0; padding: 0; }
  .others li { border-top: 1px solid var(--rule); padding: 6px 0; }
  .other { display: flex; align-items: center; gap: 10px; min-height: 40px; font-size: 14.5px; }
  .other small { font-size: 11.5px; color: var(--ink-3); }
  .tier { color: var(--sage) !important; }
  .push { flex: 1; }
</style>
