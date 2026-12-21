<script>
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Minus from "@lucide/svelte/icons/minus";
  import Square from "@lucide/svelte/icons/square";
  import Copy from "@lucide/svelte/icons/copy";
  import X from "@lucide/svelte/icons/x";

  const win = getCurrentWindow();
  let maximized = $state(false);
  let focused = $state(true);

  onMount(() => {
    const sync = async () => (maximized = await win.isMaximized());
    sync();
    const offs = [win.onResized(sync), win.onFocusChanged(e => (focused = e.payload))];
    return () => offs.forEach(p => p.then(f => f()));
  });
</script>

<header class="flex h-9 shrink-0 select-none" data-tauri-drag-region>
  <div class="w-[280px] shrink-0 bg-side" data-tauri-drag-region></div>

  <div class="flex-1" data-tauri-drag-region></div>

  <div class="relative z-[60] flex transition-opacity {focused ? '' : 'opacity-80'}">
    <button onclick={() => win.minimize()} class="grid h-9 w-[46px] place-items-center text-muted transition-colors hover:bg-ink/8 hover:text-fg">
      <Minus size={16} strokeWidth={1.6} />
    </button>
    <button onclick={() => win.toggleMaximize()} class="grid h-9 w-[46px] place-items-center text-muted transition-colors hover:bg-ink/8 hover:text-fg">
      {#if maximized}
        <Copy size={13} strokeWidth={1.7} class="-scale-x-100" />
      {:else}
        <Square size={13} strokeWidth={1.7} />
      {/if}
    </button>
    <button onclick={() => win.close()} class="grid h-9 w-[46px] place-items-center text-muted transition-colors hover:bg-[#e81123] hover:text-white">
      <X size={17} strokeWidth={1.6} />
    </button>
  </div>
</header>
