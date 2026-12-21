<script>
  import { flip } from "svelte/animate";
  import { fade, fly } from "svelte/transition";
  import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
  import ArrowDownLeft from "@lucide/svelte/icons/arrow-down-left";
  import TransferCard from "./TransferCard.svelte";
  import { app, clearHistory, human, reveal } from "./store.svelte.js";
  import { i18n, result, t } from "./i18n.svelte.js";
  import { iconFor, splitName } from "./fileKind.js";

  function when(ms) {
    const d = new Date(ms);
    const sameDay = d.toDateString() === new Date().toDateString();
    const opts = sameDay ? { hour: "2-digit", minute: "2-digit" } : { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" };
    return d.toLocaleString(i18n.lang, opts);
  }
  const live = $derived([...app.transfers].sort((a, b) => (b.state === "active") - (a.state === "active")));
</script>

<div class="scroll-thin min-h-0 flex-1 overflow-y-auto px-5 pt-4 pb-4">
  {#if app.transfers.length}
    <div class="mb-2 text-[12px] font-semibold tracking-wide text-muted uppercase">{t("hist.now")}</div>
    {#each live as tr (tr.key)}
      <div animate:flip={{ duration: 200 }} in:fly={{ y: -8, duration: 200 }} out:fade={{ duration: 150 }}>
        <TransferCard t={tr} />
      </div>
    {/each}
    <div class="h-3"></div>
  {/if}

  {#if app.history.length}
    <div class="mb-1.5 text-[12px] font-semibold tracking-wide text-muted uppercase">{t("hist.past")}</div>
    {#each app.history as h (h.key)}
      {@const Icon = iconFor(splitName(h.name).ext)}
      <div
        role="button"
        tabindex="0"
        onkeydown={e => e.key === "Enter" && h.ok && h.path && reveal(h.path)}
        class="-mx-2 flex items-center gap-3 rounded-xl px-2 py-2 transition-colors outline-none select-none hover:bg-card-hi focus-visible:bg-card-hi {h.ok && h.path ? 'cursor-pointer' : ''}"
        title={h.ok && h.path ? t("hist.reveal") : null}
        onclick={() => h.ok && h.path && reveal(h.path)}
        animate:flip={{ duration: 200 }}
        in:fade={{ duration: 200 }}
      >
        <div class="relative grid size-9 shrink-0 place-items-center rounded-[10px] bg-ink/6 text-fg/75">
          <Icon size={18} strokeWidth={1.7} />
          <span class="absolute -right-1 -bottom-1 grid size-4 place-items-center rounded-full border-2 border-side {h.ok ? 'bg-ok' : 'bg-bad'} text-white">
            {#if h.out}<ArrowUpRight size={9} strokeWidth={3} />{:else}<ArrowDownLeft size={9} strokeWidth={3} />{/if}
          </span>
        </div>
        <div class="min-w-0 flex-1">
          <div class="truncate text-[14px]">{h.name}</div>
          {#if h.ok}
            <div class="truncate text-[12px] text-muted">
              {t(h.out ? "hist.to" : "hist.from", { who: h.who })} · {human(h.size)} · {when(h.at)}
            </div>
          {:else}
            <div class="truncate text-[12px] text-muted" title={result(h.text)}>
              {t(h.out ? "hist.to" : "hist.from", { who: h.who })} · {result(h.text)}
            </div>
          {/if}
        </div>
      </div>
    {/each}
  {:else if !app.transfers.length}
    <div class="grid h-full place-items-center pb-10 text-center text-[13.5px] text-muted">{t("hist.empty")}</div>
  {/if}
</div>

{#if app.history.length}
  <div class="px-5 pb-5">
    <button
      onclick={clearHistory}
      class="flex h-9 w-full items-center justify-center gap-1.5 rounded-[10px] border border-line bg-card text-sm transition-colors hover:bg-card-hi"
    >
      {t("hist.clear")}
    </button>
  </div>
{/if}
