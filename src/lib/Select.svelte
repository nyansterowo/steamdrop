<script>
  import { fade, scale } from "svelte/transition";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Check from "@lucide/svelte/icons/check";

  let { value, options, onchange } = $props();

  let open = $state(false);
  let root = $state();
  const current = $derived(options.find(o => o.value === value) ?? options[0]);

  function pick(v) {
    open = false;
    if (v !== value) onchange(v);
  }
</script>

<svelte:window
  onpointerdown={e => open && root && !root.contains(e.target) && (open = false)}
  onkeydowncapture={e => {
    if (open && e.key === "Escape") {
      e.stopPropagation();
      open = false;
    }
  }}
/>

<div class="relative" bind:this={root}>
  <button
    onclick={() => (open = !open)}
    class="group flex h-9 w-[190px] items-center gap-2 rounded-[10px] border bg-ink/[.04] px-3 text-left text-sm transition-colors
      {open ? 'border-ink/20 bg-ink/[.07]' : 'border-ink/8 hover:border-ink/15 hover:bg-ink/[.06]'}"
  >
    {#if current.swatch}
      <span class="size-3.5 shrink-0 rounded-full border border-ink/25" style:background={current.swatch}></span>
    {/if}
    <span class="flex-1 truncate">{current.label}</span>
    <ChevronDown
      size={16}
      class="shrink-0 text-muted transition-transform duration-300 ease-[cubic-bezier(.34,1.56,.64,1)] {open ? 'rotate-180 text-fg' : ''}"
    />
  </button>

  {#if open}
    <div
      class="absolute top-full right-0 z-10 mt-1.5 w-full origin-top rounded-xl border border-line bg-card p-1 shadow-lg shadow-black/35 in-data-[theme=light]:shadow-[0_6px_18px_-6px_rgba(0,0,0,.12)]"
      in:scale={{ start: 0.95, duration: 140 }}
      out:fade={{ duration: 90 }}
    >
      {#each options as o (o.value)}
        <button
          onclick={() => pick(o.value)}
          class="flex h-9 w-full items-center gap-2 rounded-lg px-2.5 text-left text-sm transition-colors
            {o.value === value ? 'text-fg' : 'text-fg/70 hover:bg-ink/5 hover:text-fg'}"
        >
          {#if o.swatch}
            <span class="size-3.5 shrink-0 rounded-full border border-ink/25" style:background={o.swatch}></span>
          {/if}
          <span class="flex-1 truncate">{o.label}</span>
          {#if o.value === value}
            <Check size={15} class="shrink-0 text-muted" />
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
