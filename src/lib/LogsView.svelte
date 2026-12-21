<script>
  import { app, clearLog } from "./store.svelte.js";
  import { t } from "./i18n.svelte.js";

  let box = $state();

  $effect(() => {
    app.log.length;
    if (box) box.scrollTop = box.scrollHeight;
  });
</script>

<div class="flex min-h-0 flex-1 flex-col px-5 pt-4 pb-5">
  <div
    bind:this={box}
    class="scroll-thin min-h-0 flex-1 overflow-y-auto rounded-xl border border-line bg-bg px-3.5 py-3 font-mono text-[12.5px] leading-relaxed select-text"
  >
    {#each app.log as line}
      <div class="break-words"><span class="text-muted">{line.time}</span>&nbsp;&nbsp;{line.text}</div>
    {/each}
  </div>
  <button
    onclick={clearLog}
    disabled={!app.log.length}
    class="mt-3 flex h-9 items-center justify-center gap-1.5 rounded-[10px] border border-line bg-card text-sm transition-colors hover:bg-card-hi disabled:pointer-events-none disabled:opacity-40"
  >
    {t("con.clear")}
  </button>
</div>
