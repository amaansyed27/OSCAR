<!--
  Providers and keys, as a split: the providers you use on the left (each with a dot per key),
  "Add a provider" at the foot of that list, and the chosen one on the right. A key's dot
  blinks when it answered in the last few minutes; a resting key refills like a timer.
  Search keys live on the Search page.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { count, privacy } from "../../lib/models";
  import { colorOf } from "../../lib/colors";
  import type { CredentialSummary, Provider } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";
  import CustomEndpoint from "./CustomEndpoint.svelte";

  const FREE_TIERS = ["groq", "gemini", "nvidia", "openrouter", "ollama", "cerebras", "huggingface", "sambanova"];
  const OWN = ["azure", "bedrock", "vertex", "baseten", "cloudflare"];
  /** One of the owner's own endpoints (each has its own generated id). */
  const isCustom = (x: Provider) => x.id.startsWith("custom-") && x.id !== "custom-openai" && x.id !== "custom-anthropic";
  const onThisComputer = (x: Provider) => /^https?:\/\/(localhost|127\.|\[::1\])/i.test(x.base);
  const PROTOCOL: Record<string, string> = { openai: "OpenAI Chat Completions", anthropic: "Anthropic Messages", gemini: "Gemini" };
  /** The custom endpoint form: "new", or the endpoint being edited. */
  let custom = $state<string | null>(null);
  let deleting = $state<string | null>(null);
  const rank = (id: string) => (FREE_TIERS.includes(id) ? FREE_TIERS.indexOf(id) : FREE_TIERS.length);
  const s = $derived(app.settings!);
  const inference = $derived(app.providers.filter((p) => p.kind !== "search" && p.protocol !== "restricted"));
  const connected = $derived(inference.filter((p) => p.credentials.length || isCustom(p)));
  const others = $derived(inference.filter((p) => !p.credentials.length && !isCustom(p)).sort((a, b) => rank(a.id) - rank(b.id) || a.name.localeCompare(b.name)));
  const allKeys = $derived(connected.flatMap((p) => p.credentials));
  const envKeys = $derived(allKeys.filter((c) => c.source.startsWith("env")));
  const allFree = $derived(envKeys.length > 0 && envKeys.every((c) => c.free_account));
  const tally = $derived.by(() => {
    const t = { ok: 0, wait: 0, bad: 0, off: 0, new: 0 };
    for (const c of allKeys) t[health(c).tone]++;
    return t;
  });
  let picked = $state<string | null>(null);
  const current = $derived(picked ?? connected[0]?.id ?? "add");
  const p = $derived(current === "add" ? null : app.providers.find((x) => x.id === current) ?? null);
  let shelf = $state<"free" | "paid" | "own" | "relays">("free");
  const shelfOf = (o: Provider) => (o.relay ? "relays" : FREE_TIERS.includes(o.id) ? "free" : OWN.includes(o.id) ? "own" : "paid");
  const shelfList = $derived(others.filter((o) => shelfOf(o) === shelf));
  let adding = $state<string | null>(null);
  let secret = $state("");
  let nickname = $state("");
  let saving = $state(false);
  let message = $state<{ provider: string; text: string; ok: boolean } | null>(null);
  let checking = $state<string | null>(null);
  // Resting keys refill against the rest they had when this page opened.
  let now = $state(Date.now() / 1000);
  const restFrom = new Map<string, number>();
  $effect(() => {
    const t = setInterval(() => (now = Date.now() / 1000), 1000);
    return () => clearInterval(t);
  });
  function rest(c: CredentialSummary): number | null {
    const left = c.cooldown_until - now;
    if (left <= 0 || left > 86400) return null;
    if (!restFrom.has(c.id)) restFrom.set(c.id, left);
    return 1 - left / (restFrom.get(c.id) || left);
  }
  const recent = (c: CredentialSummary) => !!c.last_success && Date.now() - new Date(c.last_success).getTime() < 180_000;

  async function checkNow(provider: string) {
    checking = provider;
    try {
      if (provider.startsWith("custom-")) await app.call("checkEndpoint", provider);
      else await app.call("checkModels", { provider });
      await app.refresh();
      const ok = app.models.filter((m) => m.provider === provider && m.verified).length;
      message = { provider, ok: ok > 0, text: ok ? `${ok} ${ok === 1 ? "model" : "models"} answered. You can start talking.` : "No model answered yet. Try again in a minute, or check the key." };
    } catch (e) {
      message = { provider, ok: false, text: (e as Error).message };
    } finally {
      checking = null;
      app.checking = null;
    }
  }
  const neverBills = async (p: Provider, on: boolean) => (await app.call("setNeverBills", { provider: p.id, on }), await app.refresh());
  const relayIn = async (p: Provider, on: boolean) => (await app.call("setRelayWaterfalls", { provider: p.id, on }), await app.refresh());
  async function act(change: { id: string; enabled?: boolean; remove?: boolean; free_account?: boolean }) {
    await app.call("credentialAction", change).catch((e) => (message = { provider: "", text: (e as Error).message, ok: false }));
    await app.refresh();
  }
  async function save(target: Provider) {
    saving = true;
    try {
      await app.call("saveCredential", { provider: target.id, secret: secret.trim(), nickname: nickname.trim() || undefined });
      secret = "";
      nickname = "";
      adding = null;
      picked = target.id;
      const found = await app.call("discoverModels", { provider: target.id }).catch(() => null);
      message = { provider: target.id, ok: true, text: found ? `Saved. ${count(found.models, "model")} found. Check which ones answer on this key:` : "Saved." };
      await app.refresh();
    } catch (e) {
      message = { provider: target.id, ok: false, text: (e as Error).message };
    } finally {
      saving = false;
    }
  }
  function health(c: CredentialSummary): { tone: "ok" | "off" | "wait" | "bad" | "new"; text: string } {
    if (!c.enabled) return { tone: "off", text: "Off" };
    if (c.cooldown_until > now + 86400) return { tone: "bad", text: c.last_error ?? "Refused by the provider" };
    if (c.cooldown_until > now) return { tone: "wait", text: `Resting · ${Math.ceil((c.cooldown_until - now) / 60)} min` };
    if (c.last_error) return { tone: "bad", text: c.last_error };
    if (c.last_success || c.last_check_status === "works") return { tone: "ok", text: "Works" };
    return { tone: "new", text: "Not used yet" };
  }
  const slot = (c: CredentialSummary) => c.source.replace(/^environment:|^env:?/, "");
  const from = (c: CredentialSummary) => (c.source.startsWith("env") ? `.env.local${slot(c) ? ` · ${slot(c)}` : ""}` : "saved in OSCAR");
  const label = (c: CredentialSummary, i: number) => (c.source.startsWith("env") && (c.nickname === slot(c) || !c.nickname) ? `Key ${i + 1}` : c.nickname);
  const tallyText = $derived(
    [tally.wait && `${tally.wait} resting`, tally.bad && `${tally.bad} refused`, tally.off && `${tally.off} off`, tally.new && `${tally.new} not used yet`].filter(Boolean).join(" · ") || "All answering",
  );
  const working = (x: Provider) => x.credentials.filter((c) => health(c).tone === "ok").length;
  // Dev builds use one key slot; only a fallback is worth a word.
  const keySlot = (x: Provider) => (x.key_slot && x.key_slot.using !== x.key_slot.wanted ? ` · Using key ${x.key_slot.using}, no key ${x.key_slot.wanted}` : "");
  const sub = (x: Provider) => (x.credentials.length ? `${working(x)} of ${x.credentials.length} working${keySlot(x)}` : `No key · ${x.model_count} ${x.model_count === 1 ? "model" : "models"}`);
  async function remove(x: Provider) {
    await app.call("removeProvider", x.id).catch((e) => (message = { provider: x.id, text: (e as Error).message, ok: false }));
    deleting = null;
    picked = null;
    await app.refresh();
  }
  function added(id: string) {
    custom = null;
    picked = id;
    message = { provider: id, ok: true, text: "Saved. Check models to see which answer." };
  }
</script>

<h2>Providers and keys</h2>
<p class="lede">Your own keys, kept on this computer and encrypted by Windows.</p>

{#if allKeys.length}
  <div class="hero">
    <div class="big"><span>{tally.ok}</span><small> of {count(allKeys.length, "key")} working</small></div>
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
    <div class="say"><b>Start with one free key.</b>Groq is the quickest: sign in, create a key, paste it under Add a provider. Google AI Studio, NVIDIA and OpenRouter also give free keys.</div>
  </div>
{/if}

<div class="split">
  <nav class="list" aria-label="Providers">
    {#each connected as x (x.id)}
      <button class="pick" aria-current={current === x.id ? "true" : undefined} onclick={() => ((picked = x.id), (adding = null), (custom = null), (deleting = null))}>
        <i class="swatch" style:background={colorOf(x.id)}></i>
        <span class="pn">{x.name}<small>{sub(x)}</small></span>
        <span class="pdots">{#each x.credentials as c (c.id)}<i class="dot {health(c).tone}" class:blink={recent(c)}></i>{/each}</span>
      </button>
    {/each}
    <button class="pick add" aria-current={current === "add" ? "true" : undefined} onclick={() => (picked = "add")}>
      <span class="plus"><Icon name="plus" size={15} /></span>
      <span class="pn">Add a provider<small>{others.length ? `${others.length} more` : "All added"}</small></span>
    </button>
  </nav>

  <section class="detail">
    {#key current}
      <div class="in">
        {#if p}
          {@const pol = privacy(p)}
          <header class="dh">
            <i class="swatch big" style:background={colorOf(p.id)}></i>
            <div>
              <h3>{p.name}</h3>
              <p>
                {#if isCustom(p)}
                  <span>{onThisComputer(p) ? "On this computer · costs nothing" : "Your endpoint · its own terms"}</span>
                {:else}
                  <span class:trains={pol.trains} class="pol" title={pol.text}>{pol.label}</span>
                {/if}
                <label class="tog wf" title="On: a model here with no listed price is free on a key you marked as a free account, so the check and Auto Free may use it. Off: only models with a listed price of zero are.">Never bills my free key <Switch on={!p.bills_free_accounts} label="{p.name} never bills a free-account key" change={(v) => neverBills(p, v)} /></label>
                {#if p.relay}
                  <label class="tog wf" title="Auto Free, Efficient and Super use this relay while this is on. Picking its models by hand always works.">Use in Auto <Switch on={p.in_waterfalls} label="Let Auto waterfalls use {p.name}" change={(v) => relayIn(p, v)} /></label>
                {/if}
                <span class="mono">{p.model_count} {p.model_count === 1 ? "model" : "models"}</span>
                {#if p.account_from_environment}<span>Account ID from your environment</span>{/if}
              </p>
            </div>
            {#if p.docs}<button class="btn" onclick={() => app.openLink(p.docs!)}>Docs</button>{/if}
            {#if isCustom(p) && custom !== p.id}
              <button class="btn" onclick={() => ((custom = p.id), (deleting = null))}>Edit</button>
              <button class="btn" onclick={() => (deleting = p.id)}>Delete</button>
            {/if}
          </header>
          {#if isCustom(p)}
            <p class="endpoint"><span class="mono">{p.base}</span><span>{PROTOCOL[p.protocol] ?? p.protocol}</span></p>
            {#if deleting === p.id}
              <div class="confirm" role="alertdialog" aria-label="Delete {p.name}">
                <span>Delete {p.name} with its {p.model_count} {p.model_count === 1 ? "model" : "models"}{p.credentials.length ? " and its key" : ""}? This can't be undone.</span>
                <button class="btn danger" onclick={() => remove(p)}>Delete</button>
                <button class="btn" onclick={() => (deleting = null)}>Keep</button>
              </div>
            {/if}
            {#if custom === p.id}
              <CustomEndpoint editing={p} done={added} cancel={() => (custom = null)} />
            {:else}
              {#if !p.credentials.length}<p class="quiet nokey">No key: a server on this computer.</p>{/if}
              <button class="btn checkbtn" disabled={checking === p.id} onclick={() => checkNow(p.id)}>Check models</button>
            {/if}
          {/if}
          <ul class="keys">
            {#each p.credentials as c, i (c.id)}
              {@const h = health(c)}
              {@const r = rest(c)}
              <li>
                {#if r !== null}
                  <span class="timer" style:--f={r} title={h.text} aria-label={h.text}></span>
                {:else}
                  <span class="dot {h.tone}" class:blink={recent(c)} aria-hidden="true"></span>
                {/if}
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
          {#if adding !== p.id}<button class="link more" onclick={() => ((adding = p.id), (secret = ""))}>+ Add another key</button>{/if}
          {@render addForm(p)}
        {:else}
          <header class="dh">
            <div><h3>Add a provider</h3><p>Paste a key and OSCAR finds its models.</p></div>
            <div class="seg" role="group" aria-label="Kind of provider">
              <button aria-pressed={shelf === "free"} onclick={() => (shelf = "free")}>Free tier</button>
              <button aria-pressed={shelf === "paid"} onclick={() => (shelf = "paid")}>Paid</button>
              <button aria-pressed={shelf === "own"} onclick={() => (shelf = "own")}>Your own endpoint</button>
              <button aria-pressed={shelf === "relays"} onclick={() => (shelf = "relays")}>Relays</button>
            </div>
          </header>
          {#if shelf === "own"}
            <div class="orow" class:open={custom === "new"}>
              <div class="oh">
                <span class="on">Add a custom endpoint</span>
                <span class="meta">Any OpenAI- or Anthropic-compatible URL, or a server on this computer</span>
                <span class="push"></span>
                {#if custom !== "new"}<button class="btn" onclick={() => (custom = "new")}>Add</button>{/if}
              </div>
              {#if custom === "new"}<CustomEndpoint done={added} cancel={() => (custom = null)} />{/if}
            </div>
          {/if}
          {#each shelfList as o (o.id)}
            {@const pol = privacy(o)}
            <div class="orow" class:open={adding === o.id}>
              <div class="oh">
                <span class="on">{o.name}</span>
                <span class="meta pol" class:trains={pol.trains} title={pol.text}>{o.relay ? pol.label : pol.trains ? "May train" : "No training"}</span>
                <span class="push"></span>
                {#if o.docs}<button class="link" onclick={() => app.openLink(o.docs!)}>Get a key</button>{/if}
                {#if adding !== o.id}<button class="btn" onclick={() => ((adding = o.id), (secret = ""))}>Add key</button>{/if}
              </div>
              {@render addForm(o)}
            </div>
          {:else}
            <p class="quiet">Every provider of this kind is already added.</p>
          {/each}
        {/if}
      </div>
    {/key}
  </section>
</div>

<div class="group">
  <h3>When a key is busy</h3>
  <div class="line">
    <div class="what">
      <b>Move to another key at a limit</b>
      <span>Groq's and OpenRouter's terms forbid pooling accounts to get round limits.</span>
    </div>
    <Switch on={s.rotate_keys} label="Move to another key at a limit" change={(v) => app.choose({ rotate_keys: v })} />
  </div>
</div>

{#snippet addForm(target: Provider)}
  {#if adding === target.id}
    <form class="add" onsubmit={(e) => (e.preventDefault(), save(target))}>
      <input class="field" type="password" autocomplete="off" placeholder="Paste the {target.name} key" bind:value={secret} aria-label="{target.name} key" />
      <input class="field nick" placeholder="Name (optional)" bind:value={nickname} aria-label="Key name" />
      <button class="btn primary" disabled={saving || secret.trim().length < 8}>{saving ? "Saving…" : "Save"}</button>
      <button type="button" class="btn" onclick={() => (adding = null)}>Cancel</button>
    </form>
  {/if}
  {#if checking === target.id}
    <p class="msg">{app.checking || "Starting the check…"}</p>
  {:else if message?.provider === target.id}
    <p class="msg" class:bad={!message.ok}>
      {message.text}
      {#if message.text.endsWith(":")}<button class="btn primary go" onclick={() => checkNow(target.id)}>Check models</button>{/if}
    </p>
  {/if}
{/snippet}

<style>
  .freeacc { display: flex; align-items: center; gap: 14px; padding-left: 24px; border-left: 1px solid var(--rule-2); }
  .freeacc b { display: block; font-weight: 400; }
  .freeacc small { font-size: 12.5px; color: var(--ink-3); }
  .start { background: var(--accent-soft); }

  .split { max-width: 980px; display: grid; grid-template-columns: 250px 1fr; min-height: 340px; margin-bottom: 34px; border: 1px solid var(--rule); border-radius: 16px; overflow: hidden; }
  .list { display: flex; flex-direction: column; gap: 2px; padding: 8px; border-right: 1px solid var(--rule); background: var(--sunk); }
  .pick { display: grid; grid-template-columns: 10px 1fr auto; align-items: center; gap: 11px; padding: 8px 10px; border-radius: 10px; text-align: left; color: var(--ink-2); transition: background var(--fast) var(--ease); }
  .pick:hover { background: var(--hover); color: var(--ink); }
  .pick[aria-current="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--lift, 0 1px 2px rgb(0 0 0 / .1)); }
  .pn { min-width: 0; font-size: 14px; line-height: 20px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pn small { display: block; font-size: 12px; line-height: 16px; color: var(--ink-3); }
  .add.pick { margin-top: auto; }
  .plus { display: grid; place-items: center; align-self: start; height: 20px; width: 10px; color: var(--accent); }
  .swatch { width: 10px; height: 10px; border-radius: 3px; flex: none; }
  .pick .swatch { align-self: start; margin-top: 5px; } /* on the name's 20px line */
  .swatch.big { width: 14px; height: 14px; border-radius: 4px; margin-top: 7px; }
  .pdots { display: inline-flex; align-items: center; align-self: start; height: 20px; gap: 3px; }
  .dot { width: 7px; height: 7px; border-radius: 50%; flex: none; background: var(--rule-2); }
  .keys .dot { width: 9px; height: 9px; }
  .dot.ok { background: var(--sage); }
  .dot.wait { background: var(--warn); }
  .dot.bad { background: var(--accent-fill); }
  .dot.new { background: transparent; box-shadow: inset 0 0 0 1.5px var(--ink-3); }
  .dot.off { background: var(--rule-2); }
  /* Used in the last few minutes: the dot breathes, like a light on a router. */
  .dot.blink { animation: blink 1.6s var(--ease) infinite; }
  @keyframes blink { 50% { opacity: .35; transform: scale(.75); } }
  /* A resting key: a ring that fills as its rest runs out. */
  .timer { width: 12px; height: 12px; border-radius: 50%; background: conic-gradient(var(--warn) calc(var(--f) * 360deg), var(--rule-2) 0); mask: radial-gradient(circle, transparent 3px, #000 3.5px); transition: background 1s linear; }

  .detail { min-width: 0; background: var(--paper); }
  .in { padding: 18px 22px 16px; animation: slide var(--mid) var(--ease); }
  @keyframes slide { from { opacity: 0; transform: translateX(10px); } }
  .dh { display: flex; align-items: flex-start; gap: 14px; margin-bottom: 10px; }
  .dh > div:not(.seg) { flex: 1; min-width: 0; }
  .dh h3 { margin: 0; font-weight: 400; font-size: 19px; }
  .dh p { display: flex; flex-wrap: wrap; gap: 2px 14px; margin: 2px 0 0; font-size: 12.5px; color: var(--ink-3); }
  .pol { color: var(--sage); }
  .pol.trains { color: var(--warn); }
  .keys { list-style: none; margin: 0; padding: 0; }
  .keys li { display: grid; grid-template-columns: 12px 1fr minmax(0, 190px) auto auto 30px; align-items: center; gap: 14px; padding: 9px 0; border-top: 1px solid var(--rule); }
  .name { min-width: 0; font-size: 14px; line-height: 20px; }
  .keys li > .dot, .keys li > .timer { align-self: start; margin-top: calc((20px - var(--h)) / 2); } /* on the key name's line */
  .keys li > .dot { --h: 9px; }
  .keys li > .timer { --h: 12px; }
  .name small { display: block; line-height: 16px; font-size: 12px; color: var(--ink-3); font-family: "DM Mono", monospace; }
  .state { font-size: 12.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state.bad { color: var(--accent); }
  .state.ok { color: var(--sage); }
  .state.wait { color: var(--warn); }
  .tog { display: inline-flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--ink-3); }
  .icon { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 8px; color: var(--ink-3); }
  button.icon:hover { background: var(--hover); color: var(--accent); }
  .orow { border-top: 1px solid var(--rule); }
  .oh { display: flex; align-items: center; gap: 12px; min-height: 46px; }
  .on { font-size: 14.5px; }
  .meta { font-size: 12.5px; color: var(--ink-3); }
  .link { font-size: 13px; color: var(--accent); }
  .more { margin-top: 10px; }
  .push { flex: 1; }
  .add:not(.pick) { display: flex; flex-wrap: wrap; gap: 8px; padding: 10px 0 6px; }
  .add .field { flex: 2 1 240px; width: auto; }
  .add .nick { flex: 1 1 130px; }
  .msg { margin: 6px 0 4px; font-size: 13px; color: var(--sage); }
  .msg.bad { color: var(--accent); }
  .go { margin-left: 8px; height: 30px; }
  .quiet { color: var(--ink-3); font-size: 14px; }
  .endpoint { display: flex; flex-wrap: wrap; gap: 4px 14px; margin: 0 0 8px; font-size: 12.5px; color: var(--ink-3); }
  .endpoint .mono { font-family: "DM Mono", monospace; color: var(--ink-2); }
  .confirm { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin: 4px 0 10px; padding: 10px 12px; border-radius: 10px; background: var(--accent-soft); font-size: 13.5px; }
  .confirm span { flex: 1 1 260px; }
  .danger { color: var(--accent); }
  .nokey { margin: 0 0 6px; font-size: 13px; }
  .checkbtn { margin: 2px 0 10px; }
  @media (max-width: 900px) {
    .split { grid-template-columns: 1fr; }
    .list { flex-direction: row; overflow-x: auto; border-right: 0; border-bottom: 1px solid var(--rule); }
    .pick .pdots, .pn small { display: none; }
    .keys li { grid-template-columns: 12px 1fr auto auto 30px; }
    .state { display: none; }
  }
  @media (prefers-reduced-motion: reduce) { .dot.blink, .in { animation: none; } .timer { transition: none; } }
</style>
