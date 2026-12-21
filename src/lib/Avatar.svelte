<script>
  import { app } from "./store.svelte.js";

  let { id, name = "", size = 38 } = $props();

  const hue = $derived([...String(id)].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 0));
  const letter = $derived((name.trim()[0] ?? "?").toUpperCase());
  const src = $derived(app.avatars[id]);
</script>

{#if src}
  <img {src} alt="" class="shrink-0 rounded-full object-cover" style:width="{size}px" style:height="{size}px" />
{:else}
  <div
    class="grid shrink-0 place-items-center rounded-full font-semibold text-white"
    style:width="{size}px"
    style:height="{size}px"
    style:font-size="{size * 0.42}px"
    style:background="hsl({hue} 40% 45%)"
  >
    {letter}
  </div>
{/if}
