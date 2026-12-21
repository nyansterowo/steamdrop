<script>
  import { fade } from "svelte/transition";
  import CloudOff from "@lucide/svelte/icons/cloud-off";
  import { t } from "./i18n.svelte.js";

  let { err = false } = $props();
</script>

<div class="col-start-1 row-start-1 flex min-h-[340px] flex-col items-center justify-center pb-10 text-center" in:fade={{ duration: 220, delay: 60 }} out:fade={{ duration: 160 }}>
  {#if err}
    <CloudOff size={44} strokeWidth={1.5} class="mb-4 text-bad" />
    <h2 class="text-[20px] font-semibold">{t("conn.err")}</h2>
    <p class="mt-1.5 max-w-[420px] text-[13.5px] text-muted">{t("conn.errHint")}</p>
  {:else}
    <div class="mb-5 size-10 animate-spin rounded-full border-[2.5px] border-ink/12 border-t-fg [animation-duration:.9s]"></div>
    <h2 class="text-[20px] font-semibold">{t("conn.wait")}</h2>
  {/if}
</div>
