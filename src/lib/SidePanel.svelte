<script>
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import SettingsView from "./SettingsView.svelte";
  import LogsView from "./LogsView.svelte";
  import HistoryView from "./HistoryView.svelte";
  import { app } from "./store.svelte.js";

  function close() {
    app.panel = null;
  }
</script>

<svelte:window onkeydown={e => app.panel && e.key === "Escape" && close()} />

{#if app.panel}
  <div class="pointer-events-none fixed inset-0 z-40 bg-black/45 in-data-[theme=light]:bg-black/20" transition:fade={{ duration: 180 }}></div>
  <div class="fixed inset-x-0 top-0 z-40 h-9" data-tauri-drag-region></div>
  <button class="fixed inset-x-0 top-9 bottom-0 z-40 cursor-default" onclick={close} aria-label="close"></button>

  <aside
    class="fixed top-0 right-0 bottom-0 z-50 flex w-[clamp(380px,34vw,620px)] flex-col border-l border-line bg-side shadow-[-24px_0_48px_-12px_rgba(0,0,0,.45)] in-data-[theme=light]:shadow-[-6px_0_20px_-10px_rgba(0,0,0,.18)]"
    transition:fly={{ x: 420, duration: 260, easing: cubicOut, opacity: 1 }}
  >
    <div class="h-9 shrink-0" data-tauri-drag-region></div>
    {#if app.panel === "settings"}
      <SettingsView />
    {:else if app.panel === "history"}
      <HistoryView />
    {:else}
      <LogsView />
    {/if}
  </aside>
{/if}
