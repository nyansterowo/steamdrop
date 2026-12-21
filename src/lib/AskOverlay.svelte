<script>
  import { fade, scale } from "svelte/transition";
  import Avatar from "./Avatar.svelte";
  import { answer, app, human } from "./store.svelte.js";
  import { t } from "./i18n.svelte.js";
  import { iconFor, splitName } from "./fileKind.js";

  const groups = $derived.by(() => {
    const map = new Map();
    for (const a of app.asks) {
      if (!map.has(a.peer)) map.set(a.peer, []);
      map.get(a.peer).push(a);
    }
    return [...map.values()];
  });
  const group = $derived(groups[0]);
  const total = $derived(group ? group.reduce((s, a) => s + a.size, 0) : 0);

  function reply(accept) {
    for (const a of group) answer(a, accept);
  }
</script>

{#if group}
  <div class="fixed inset-0 z-[55] bg-black/60 backdrop-blur-[2px]" transition:fade={{ duration: 200 }}>
    <div class="absolute inset-x-0 top-0 h-9" data-tauri-drag-region></div>
    <div class="scroll-thin absolute inset-0 top-9 overflow-y-auto">
      <div class="grid min-h-full place-items-center px-8 py-10">
        {#key group[0].peer}
          <div class="flex w-full max-w-[400px] flex-col items-center text-center text-white" in:scale={{ start: 0.96, duration: 220 }}>
            <div class="flex max-w-full items-center gap-3">
              <Avatar id={group[0].peer} name={group[0].who} size={48} />
              <div class="min-w-0 truncate text-left text-[18px] font-semibold">{group[0].who}</div>
            </div>

            <div class="mt-5 text-[13.5px] text-white/65">
              {group.length === 1 ? t("ask.wantsOne") : t("ask.wants", { n: group.length })}
            </div>

            <div class="scroll-thin mt-2 max-h-[40vh] w-full overflow-y-auto {group.length > 8 ? 'py-2 [mask-image:linear-gradient(transparent,#000_18px,#000_calc(100%-18px),transparent)]' : ''}">
              {#each group as a (a.id)}
                {@const Icon = iconFor(splitName(a.name).ext)}
                <div class="flex items-center justify-center gap-1.5 py-0.5" transition:fade={{ duration: 150 }}>
                  <Icon size={14} strokeWidth={1.8} class="shrink-0 text-white/50" />
                  <span class="min-w-0 truncate text-[14px] font-medium">{a.name}</span>
                  <span class="shrink-0 text-[12px] text-white/45">{human(a.size)}</span>
                </div>
              {/each}
            </div>

            {#if group.length > 1}
              <div class="mt-1.5 text-[12px] text-white/45">{human(total)}</div>
            {/if}

            <div class="mt-6 flex gap-2">
              <button
                onclick={() => reply(false)}
                class="h-9 min-w-[112px] rounded-[10px] bg-white/12 px-4 text-[13.5px] font-semibold transition-colors hover:bg-white/18"
              >
                {t("ask.decline")}
              </button>
              <button
                onclick={() => reply(true)}
                class="h-9 min-w-[112px] rounded-[10px] bg-white px-4 text-[13.5px] font-semibold text-black transition hover:bg-white/90 active:scale-[.98]"
              >
                {t("ask.accept")}
              </button>
            </div>

            {#if groups.length > 1}
              <div class="mt-4 text-[12px] text-white/45">{t("ask.more", { n: groups.length - 1 })}</div>
            {/if}
          </div>
        {/key}
      </div>
    </div>
  </div>
{/if}
