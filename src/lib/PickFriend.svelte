<script>
  import { fade } from "svelte/transition";
  import { t } from "./i18n.svelte.js";
  import { app } from "./store.svelte.js";

  const none = $derived(!app.friends.length);
</script>

<div class="col-start-1 row-start-1 flex min-h-[340px] flex-col items-center justify-center pb-10 text-center" in:fade={{ duration: 220, delay: 60 }} out:fade={{ duration: 160 }}>
  <svg viewBox="0 0 160 124" class="h-[124px] w-[160px]" aria-hidden="true">
    <rect x="46" y="24" width="62" height="82" rx="12" transform="rotate(-11 77 65)" class="fill-card-hi stroke-line" stroke-width="2" />
    <g transform="rotate(7 88 62)">
      <path d="M68 20h32l20 20v54a10 10 0 0 1-10 10H68a10 10 0 0 1-10-10V30a10 10 0 0 1 10-10z" class="fill-card stroke-ink/20" stroke-width="2" />
      <path d="M100 20v12a8 8 0 0 0 8 8h12" fill="none" class="stroke-ink/20" stroke-width="2" />
      <g fill="none" class="stroke-fg/40" stroke-width="4" stroke-linecap="round" stroke-linejoin="round">
        <path d="M82 52v32l-9-9" />
        <path d="M95 84V52l9 9" />
      </g>
    </g>
  </svg>

  <div class="mt-6">
    <h2 class="text-[22px] font-semibold">{t(none ? "pick.noneTitle" : "pick.title")}</h2>
  </div>
  <p class="mt-1.5 max-w-[380px] text-[13.5px] text-muted">{t(none ? "pick.noneHint" : "pick.hint")}</p>
</div>
