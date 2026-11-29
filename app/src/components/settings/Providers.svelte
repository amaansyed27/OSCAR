<!--
  Providers and keys. The hero is every key at a glance; each connected provider is one row
  that opens to its keys. Others wait under "Add a provider". Then web search and key rotation.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { privacy } from "../../lib/models";
  import type { CredentialSummary, Provider, SearchMode } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";

  const FREE_TIERS = ["groq", "gemini", "nvidia", "openrouter", "ollama", "tavily"];
  const rank = (id: string) => (FREE_TIERS.includes(id) ? FREE_TIERS.indexOf(id) : FREE_TIERS.length);
  const s = $derived(app.settings!);
  const connected = $derived(app.providers.filter((p) => p.credentials.length));
  const others = $derived(
    app.providers.filter((p) => !p.credentials.length).sort((a, b) => rank(a.id) - rank(b.id) || a.name.localeCompare(b.name)),
  );
  const allKeys = $derived(connected.flatMap((p) => p.credentials));
  const envKeys = $derived(allKeys.filter((c) => c.source.startsWith("env")));
  const allFree = $derived(envKeys.length > 0 && envKeys.every((c) => c.free_account));
  const tally = $derived.by(() => {
    const t = { ok: 0, wait: 0, bad: 0, off: 0, new: 0 };
    for (const c of allKeys) t[health(c).tone]++;
    return t;
  });
  let open = $state<string | null>(null);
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
      open = p.id;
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
  const label = (c: CredentialSummary, i: number) => (c.source.startsWith("env") && (c.nickname === slot(c) || !c.nickname) ? `Key ${i + 1}` : c.nickname);
  const rule = (p: Provider) =>
    p.kind === "search" ? "Web search" : p.bills_free_accounts ? "Can bill a key with credit" : "Never bills a free key";
  const tallyText = $derived(
    [tally.wait && `${tally.wait} resting`, tally.bad && `${tally.bad} refused`, tally.off && `${tally.off} off`, tally.new && `${tally.new} not used yet`].filter(Boolean).join(" · ") || "All answering",
  );
  const modes: { id: SearchMode; label: string }[] = [
    { id: "auto", label: "When needed" },
    { id: "on", label: "Always" },
    { id: "off", label: "Never" },
  ];
</script>

<h2>Providers and keys</h2>
<p class="lede">Your own keys, kept on this computer and encrypted by Windows.</p>

{#if allKeys.length}
  <div class="hero">
    <div>
      <div class="big"><span>{tally.ok}</span><small> of {allKeys.length} keys working</small></div>
      <div class="dots" aria-hidden="true">
        {#each connected as p (p.id)}
          <span class="pdots" title={p.name}>{#each p.credentials as c (c.id)}<i class="dot {health(c).tone}"></i>{/each}</span>
        {/each}
      </div>
    </div>
    <div class="say"><b>{connected.length} {connected.length === 1 ? "provider" : "providers"}</b>{tallyText}</div>
    {#if envKeys.length}
      <label class="freeacc">
        <span><b>Free accounts</b><small>{allFree ? "Nothing can cost money" : "Paid models allowed"}</small></span>
        <Switch on={allFree} label="My keys are on free accounts" change={(v) => act({ id: "environment", free_account: v })} />
      </label>
    {/if}
  </div>
{:else}
  <div class="hero start">
    <div class="say"><b>Start with one free key.</b>Groq is the quickest: sign in, create a key, paste it below. Google AI Studio, NVIDIA and OpenRouter also give free keys.</div>
  </div>
{/if}

{#if connected.length}
  <div class="group">
    <h3>Connected</h3>
    {#each connected as p (p.id)}
      {@const pol = privacy(p)}
      {@const isOpen = open === p.id}
      <div class="prow" class:open={isOpen}>
        <button class="phead" aria-expanded={isOpen} onclick={() => (open = isOpen ? null : p.id)}>
          <Icon name={isOpen ? "down" : "chevron"} size={15} />
          <span class="pname">{p.name}</span>
          <span class="pdots">{#each p.credentials as c (c.id)}<i class="dot {health(c).tone}" title={health(c).text}></i>{/each}</span>
          <span class="meta">{rule(p)}</span>
          <span class="meta pol" class:trains={pol.trains} title={pol.text}>{pol.trains ? "May train" : "No training"}</span>
          <span class="meta n">{p.kind === "search" ? "search" : `${p.model_count} ${p.model_count === 1 ? "model" : "models"}`}</span>
        </button>
        {#if isOpen}
          <div class="body">
            <ul class="keys">
              {#each p.credentials as c, i (c.id)}
                {@const h = health(c)}
                <li>
                  <span class="dot {h.tone}" aria-hidden="true"></span>
                  <span class="name">{label(c, i)}<small>{from(c)}</small></span>
                  <span class="state {h.tone}" title={h.text}>{h.text}</span>
                  <label class="tog">Free <Switch on={c.free_account} label="{c.nickname} is on a free account" change={(v) => act({ id: c.id, free_account: v })} /></label>
                  <label class="tog">On <Switch on={!!c.enabled} label="Use {c.nickname}" change={(v) => act({ id: c.id, enabled: v })} /></label>
                  {#if !c.source.startsWith("env")}
                    <button class="icon" aria-label="Delete {c.nickname}" title="Delete this key" onclick={() => act({ id: c.id, remove: true })}><Icon name="clear" size={16} /></button>
                  {:else}<span class="icon"></span>{/if}
                </li>
              {/each}
            </ul>
            <div class="foot">
              {#if p.docs}<button class="link" onclick={() => app.openLink(p.docs!)}>Docs</button>{/if}
              <span class="push"></span>
              {#if adding !== p.id}<button class="link" onclick={() => ((adding = p.id), (secret = ""))}>+ Add another key</button>{/if}
            </div>
            {@render addForm(p)}
          </div>
        {/if}
      </div>
    {/each}
  </div>
{/if}

{#if others.length}
  <div class="group">
    {#if connected.length}
      <button class="fold" aria-expanded={showOthers} onclick={() => (showOthers = !showOthers)}>
        <Icon name={showOthers ? "down" : "chevron"} size={15} />Add a provider · {others.length} more
      </button>
    {:else}<h3>Add a provider</h3>{/if}
    {#if showOthers || !connected.length}
      {#each others as p (p.id)}
        <div class="prow">
          <div class="phead static">
            <span class="pname">{p.name}</span>
            {#if FREE_TIERS.includes(p.id)}<span class="meta tier">free tier</span>{/if}
            {#if p.kind === "search"}<span class="meta">search</span>{/if}
            <span class="push"></span>
            {#if p.docs}<button class="link" onclick={() => app.openLink(p.docs!)}>Docs</button>{/if}
            {#if adding !== p.id}<button class="btn" onclick={() => ((adding = p.id), (secret = ""))}>Add key</button>{/if}
          </div>
          {@render addForm(p)}
        </div>
      {/each}
    {/if}
  </div>
{/if}

<div class="group">
  <h3>Web search</h3>
  <div class="line">
    <div class="what"><b>Search the web</b></div>
    <div class="seg" role="group" aria-label="When to search the web">
      {#each modes as m (m.id)}<button aria-pressed={s.search_mode === m.id} onclick={() => app.choose({ search_mode: m.id })}>{m.label}</button>{/each}
    </div>
  </div>
  <div class="line">
    <div class="what">
      <b>Move to another key at a limit</b>
      <span>Groq's and OpenRouter's terms forbid pooling accounts to get round limits.</span>
    </div>
    <Switch on={s.rotate_keys} label="Move to another key at a limit" change={(v) => app.choose({ rotate_keys: v })} />
  </div>
</div>

{#snippet addForm(p: Provider)}
  {#if adding === p.id}
    <form class="add" onsubmit={(e) => (e.preventDefault(), save(p))}>
      <input class="field" type="password" autocomplete="off" placeholder="Paste the {p.name} key" bind:value={secret} aria-label="{p.name} key" />
      <input class="field nick" placeholder="Name (optional)" bind:value={nickname} aria-label="Key name" />
      <button class="btn primary" disabled={saving || secret.trim().length < 8}>{saving ? "Saving…" : "Save"}</button>
      <button type="button" class="btn" onclick={() => (adding = null)}>Cancel</button>
    </form>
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
  .dots { display: flex; gap: 10px; margin-top: 8px; }
  .pdots { display: inline-flex; gap: 4px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; flex: none; background: var(--ink-4, var(--rule-2)); }
  .dot.ok { background: var(--sage); }
  .dot.wait { background: var(--warn); }
  .dot.bad { background: var(--accent-fill); }
  .dot.new { background: transparent; box-shadow: inset 0 0 0 1.5px var(--ink-3); }
  .dot.off { background: var(--rule-2); }
  .freeacc { display: flex; align-items: center; gap: 14px; padding-left: 24px; border-left: 1px solid var(--rule-2); }
  .freeacc b { display: block; font-weight: 400; }
  .freeacc small { font-size: 12.5px; color: var(--ink-3); }
  .start { background: var(--accent-soft); }
  .prow { border-top: 1px solid var(--rule); }
  .prow:last-child { border-bottom: 1px solid var(--rule); }
  .phead { width: 100%; display: flex; align-items: center; gap: 14px; min-height: 48px; text-align: left; color: var(--ink-3); }
  button.phead:hover .pname { color: var(--accent); }
  .pname { color: var(--ink); font-size: 14.5px; min-width: 150px; }
  .static .pname { min-width: 0; }
  .phead > .pdots { min-width: 60px; }
  .meta { font-size: 12.5px; color: var(--ink-3); }
  .meta.n { margin-left: auto; font-family: "DM Mono", monospace; font-size: 12px; }
  .pol { color: var(--sage); }
  .pol.trains { color: var(--warn); }
  .tier { color: var(--sage); }
  .body { padding: 0 0 12px 29px; animation: rise var(--fast) var(--ease); }
  .keys { list-style: none; margin: 0; padding: 0; }
  .keys li { display: grid; grid-template-columns: 8px 1fr minmax(0, 220px) auto auto 30px; align-items: center; gap: 14px; padding: 8px 0; border-top: 1px solid var(--rule); }
  .name { min-width: 0; font-size: 14px; }
  .name small { display: block; font-size: 12px; color: var(--ink-3); font-family: "DM Mono", monospace; }
  .state { font-size: 12.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state.bad { color: var(--accent); }
  .state.ok { color: var(--sage); }
  .tog { display: inline-flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--ink-3); }
  .icon { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 8px; color: var(--ink-3); }
  button.icon:hover { background: var(--hover); color: var(--accent); }
  .foot { display: flex; gap: 14px; padding-top: 8px; border-top: 1px solid var(--rule); }
  .link { font-size: 13px; color: var(--accent); }
  .push { flex: 1; }
  .add { display: flex; flex-wrap: wrap; gap: 8px; padding: 10px 0 6px; }
  .add .field { flex: 2 1 260px; width: auto; }
  .add .nick { flex: 1 1 140px; }
  .msg { margin: 6px 0 4px; font-size: 13px; color: var(--sage); }
  .msg.bad { color: var(--accent); }
  .go { margin-left: 8px; height: 30px; }
  .fold { display: inline-flex; align-items: center; gap: 8px; }
  @keyframes rise { from { opacity: 0; transform: translateY(-2px); } }
  @media (max-width: 900px) { .meta:not(.n) { display: none; } .keys li { grid-template-columns: 8px 1fr auto auto 30px; } .state { display: none; } }
  @media (prefers-reduced-motion: reduce) { .body { animation: none; } }
</style>
