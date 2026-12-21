<script>
  import Avatar from "./Avatar.svelte";
  import UserBar from "./UserBar.svelte";
  import { fade } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { cubicInOut } from "svelte/easing";
  import { app, netPhase } from "./store.svelte.js";
  import { t } from "./i18n.svelte.js";

  const list = $derived.by(() => {
    const q = app.search.trim().toLowerCase();
    return q ? app.friends.filter(f => f.name.toLowerCase().includes(q)) : app.friends;
  });
</script>

<aside class="relative flex w-[280px] shrink-0 flex-col bg-side px-3.5 pt-2">
  <div class="scroll-thin -mx-1.5 grid flex-1 grid-cols-1 content-start overflow-y-auto px-1.5 pb-[150px]">
    {#if netPhase() === "wait"}
      <div class="col-start-1 row-start-1" out:fade={{ duration: 160 }}>
        {#each Array(9) as _, i}
          <div class="flex items-center gap-2.5 px-2 py-[7px]">
            <div class="size-[34px] shrink-0 animate-pulse rounded-full bg-ink/8" style:animation-delay="{i * 90}ms"></div>
            <div class="flex-1 space-y-1.5">
              <div class="h-3 animate-pulse rounded bg-ink/8" style:width="{[62, 48, 70, 40, 56, 66, 44, 58, 50][i]}%" style:animation-delay="{i * 90}ms"></div>
              <div class="h-2.5 w-12 animate-pulse rounded bg-ink/6" style:animation-delay="{i * 90}ms"></div>
            </div>
          </div>
        {/each}
      </div>
    {:else}
    <div class="col-start-1 row-start-1" in:fade={{ duration: 220, delay: 60 }}>
    {#each list as f (f.id)}
      <button
        animate:flip={{ duration: 450, easing: cubicInOut }}
        onclick={() => (app.selected = f.id)}
        class="flex w-full items-center gap-2.5 rounded-[10px] px-2 py-[7px] text-left transition-colors
          {app.selected === f.id ? 'bg-accent-dim' : 'hover:bg-card-hi'}
          {!f.online && app.selected !== f.id ? 'opacity-45' : ''}"
      >
        <Avatar id={f.id} name={f.name} size={34} />
        <div class="min-w-0">
          <div class="truncate text-[14.5px]">{f.name}</div>
          <div class="text-xs {f.online ? 'text-ok' : 'text-muted'}">{t("status." + f.status)}</div>
        </div>
      </button>
    {:else}
      {#if !app.friends.length}
        <div class="pointer-events-none absolute inset-x-0 top-2 bottom-[132px] flex flex-col items-center justify-center px-8 text-center" in:fade={{ duration: 220 }}>
          <div class="text-[14px] font-medium">{t("side.empty")}</div>
          <div class="mt-1 text-[12px] leading-snug text-balance text-muted">{t("side.emptyHint")}</div>
        </div>
      {/if}
    {/each}
    </div>
    {/if}
  </div>

  <div class="pointer-events-none absolute inset-x-0 bottom-0 h-[72px] bg-gradient-to-t from-side via-side/80 to-transparent"></div>
  <div class="absolute inset-x-3.5 bottom-3.5">
    <UserBar />
  </div>
</aside>
