<script>
  import X from "@lucide/svelte/icons/x";
  import { cancelOrClose, eta, human, isLive } from "./store.svelte.js";
  import { result, t as tr } from "./i18n.svelte.js";
  import { iconFor, splitName } from "./fileKind.js";

  let { t } = $props();

  const Icon = $derived(iconFor(splitName(t.name).ext));
  const frac = $derived(t.total ? Math.min(1, t.pos / t.total) : 1);
  const live = $derived(isLive(t));
  const tone = $derived(
    t.state === "done" ? "ok" : t.state === "fail" ? "bad" : t.state === "wait" ? "warn" : t.out ? "accent" : "ok"
  );
  const line = $derived(
    t.state === "active"
      ? [
          `${Math.floor(frac * 100)}%`,
          tr("card.of", { pos: human(t.pos), total: human(t.total) }),
          tr("card.speed", { v: human(t.speed) }),
          eta(t.total - t.pos, t.speed),
        ].join("  ·  ")
      : t.textKey ? tr(t.textKey) : result(t.text)
  );
  const bar = { accent: "bg-fg", ok: "bg-fg", bad: "bg-fg/40", warn: "bg-fg" };
  const text = { accent: "text-muted", ok: "text-muted", bad: "text-muted", warn: "text-muted" };
</script>

<div class="-mx-2 px-2 py-2.5" title={t.name}>
  <div class="flex items-center gap-3">
    <div class="grid size-9 shrink-0 place-items-center rounded-[10px] bg-ink/6 text-fg/75">
      <Icon size={18} strokeWidth={1.7} />
    </div>
    <div class="min-w-0 flex-1">
      <div class="truncate text-[14px]">{t.name}</div>
      <div class="truncate text-[12px] text-muted">{tr(t.out ? "card.out" : "card.in", { who: t.who })}</div>
    </div>
    {#if live}
      <button
        onclick={() => cancelOrClose(t)}
        title={tr("card.cancel")}
        aria-label={tr("card.cancel")}
        class="shrink-0 p-1 text-muted transition-colors hover:text-fg"
      >
        <X size={17} strokeWidth={2} />
      </button>
    {/if}
  </div>

  <div class="mt-2.5 ml-12 h-1.5 overflow-hidden rounded-full bg-track">
    <div
      class="h-full rounded-full transition-[width,background-color] duration-300 ease-linear {bar[tone]}"
      style:width="{(frac * 100).toFixed(1)}%"
    ></div>
  </div>

  <div class="mt-1.5 ml-12 flex items-center gap-1.5 text-[12px] {t.state === 'active' ? 'text-muted' : text[tone]}">
    {#if t.state === "wait"}
      <svg viewBox="0 0 16 16" class="size-3.5 shrink-0 animate-spin [animation-duration:.9s]" fill="none" aria-hidden="true">
        <circle cx="8" cy="8" r="6" stroke="currentColor" stroke-opacity=".2" stroke-width="2" />
        <path d="M14 8a6 6 0 0 0-6-6" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
      </svg>
    {/if}
    <span class="min-w-0 truncate">{line}</span>
  </div>
</div>
