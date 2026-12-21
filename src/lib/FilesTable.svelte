<script>
  import { fade, slide } from "svelte/transition";
  import X from "@lucide/svelte/icons/x";
  import FilePlus from "@lucide/svelte/icons/file-plus";
  import { app, clearFiles, human, pickFiles, removeFile } from "./store.svelte.js";
  import { plural, t } from "./i18n.svelte.js";
  import { iconFor, splitName } from "./fileKind.js";

  const rows = $derived(app.files.map(f => ({ ...f, ...splitName(f.name) })));
  const total = $derived(app.files.reduce((s, f) => s + f.size, 0));
  const cols = "grid grid-cols-[minmax(0,1fr)_84px_96px_36px] items-center gap-3";
</script>

<div class="relative flex min-h-0 flex-1 flex-col">
  {#if rows.length}
    <div class="{cols} -mx-1.5 h-9 shrink-0 border-y border-ink/8 px-[18px] text-[12px] font-medium text-muted">
      <span>{t("files.name")}</span>
      <span>{t("files.type")}</span>
      <span class="text-right">{t("files.size")}</span>
      <span></span>
    </div>

    <div class="scroll-thin min-h-0 flex-1 divide-y divide-ink/[.06] overflow-y-auto">
      {#each rows as f (f.path)}
        {@const Icon = iconFor(f.ext)}
        <div class="{cols} group h-11 px-3 transition-colors hover:bg-ink/[.04]" transition:slide={{ duration: 160 }}>
          <div class="flex min-w-0 items-center gap-2.5" title={f.path}>
            <Icon size={18} strokeWidth={1.7} class="shrink-0 text-muted" />
            <span class="truncate text-[14px]">{f.base}</span>
          </div>
          <span>
            {#if f.ext}
              <span class="rounded-md bg-ink/6 px-1.5 py-0.5 font-mono text-[11.5px] tracking-wide text-fg/80 uppercase">{f.ext}</span>
            {:else}
              <span class="text-muted">—</span>
            {/if}
          </span>
          <span class="text-right text-[13px] text-muted tabular-nums">{human(f.size)}</span>
          <button
            onclick={() => removeFile(f.path)}
            title={t("files.remove")}
            aria-label={t("files.remove")}
            class="grid size-7 place-items-center rounded-lg text-muted opacity-0 transition hover:bg-ink/8 hover:text-fg group-hover:opacity-100"
          >
            <X size={15} />
          </button>
        </div>
      {/each}
    </div>

    <div class="-mx-1.5 -mb-1.5 flex h-11 shrink-0 items-center justify-between border-t border-ink/8 px-[18px] text-[13px] text-muted">
      <span>{app.files.length} {plural(app.files.length, "files")} · {human(total)}</span>
      <div class="flex items-center gap-4">
        <button onclick={pickFiles} class="transition-colors hover:text-fg">{t("files.add")}</button>
        <button onclick={clearFiles} class="transition-colors hover:text-fg">{t("files.clear")}</button>
      </div>
    </div>
  {:else}
    <button onclick={pickFiles} class="group flex flex-1 flex-col items-center justify-center rounded-xl px-6 text-center transition-colors hover:bg-ink/[.03]">
      <FilePlus size={40} strokeWidth={1.5} class="mb-3 text-muted transition-colors group-hover:text-fg" />
      <div class="text-lg font-semibold">{t("files.empty")}</div>
      <div class="mt-0.5 text-[13px] text-muted">{t("files.emptyHint")}</div>
    </button>
  {/if}

  {#if app.drag}
    <div
      class="pointer-events-none absolute inset-0 grid place-items-center rounded-xl bg-[color-mix(in_srgb,var(--color-bg),var(--color-ink)_4%)] text-lg font-semibold"
      transition:fade={{ duration: 120 }}
    >
      <svg class="absolute inset-0 size-full" aria-hidden="true">
        <rect x="0.75" y="0.75" rx="11" class="h-[calc(100%-1.5px)] w-[calc(100%-1.5px)] fill-none stroke-ink/40" stroke-width="1.5" stroke-dasharray="14 9" />
      </svg>
      <span class="relative">{t("files.release")}</span>
    </div>
  {/if}
</div>
