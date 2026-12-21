<script>
  import { tick } from "svelte";
  import { fade } from "svelte/transition";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Settings from "@lucide/svelte/icons/settings";
  import Search from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";
  import Terminal from "@lucide/svelte/icons/square-terminal";
  import History from "@lucide/svelte/icons/history";
  import Avatar from "./Avatar.svelte";
  import { app, isLive, openDir, togglePanel } from "./store.svelte.js";
  import { t } from "./i18n.svelte.js";

  let open = $state(false);
  const liveList = $derived(app.transfers.filter(isLive));
  const live = $derived(liveList.length);
  const progress = $derived.by(() => {
    const total = liveList.reduce((s, t) => s + (t.total || 0), 0);
    return total ? liveList.reduce((s, t) => s + Math.min(t.pos || 0, t.total || 0), 0) / total : 0;
  });
  const ring = 2 * Math.PI * 16.25;
  let input = $state();

  async function toggle() {
    if (open) return collapse();
    open = true;
    await tick();
    input?.focus();
  }

  function collapse() {
    app.search = "";
    open = false;
    input?.blur();
  }

  function onBlur() {
    if (!app.search.trim()) {
      app.search = "";
      open = false;
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if ((e.ctrlKey || e.metaKey) && e.code === "KeyF" && !app.panel) {
      e.preventDefault();
      toggle();
    }
  }}
/>

<div
  class="rounded-xl border border-ink/8 bg-card/45 p-2.5 shadow-[0_-8px_24px_-6px_rgba(0,0,0,.4)] backdrop-blur-md backdrop-saturate-150 in-data-[theme=light]:border-ink/6 in-data-[theme=light]:bg-side/70 in-data-[theme=light]:shadow-[0_-6px_18px_-10px_rgba(0,0,0,.12)]"
>
  <div class="flex items-center gap-2.5">
    {#if app.me}
      <Avatar id={app.me.id} name={app.me.name} size={38} />
    {/if}
    <div class="min-w-0">
      <div class="truncate font-semibold">{app.me?.name ?? ""}</div>
      <div class="flex items-center gap-1.5 text-[12.5px] text-muted">
        <span class="truncate">
          {app.net.ok
            ? app.ping
              ? t("net.ping", { ms: app.ping })
              : t("net.ok")
            : app.net.text
              ? t("net.err")
              : t("net.wait")}
        </span>
      </div>
    </div>
  </div>

  <div class="mt-2.5 flex items-center border-t border-ink/8 pt-2">
    <div
      role="search"
      class="flex h-9 min-w-9 basis-9 items-center overflow-hidden rounded-[10px] border transition-[flex-grow,background-color,border-color] duration-300 ease-[cubic-bezier(.22,1,.36,1)]
        {open
        ? 'grow border-ink/10 bg-ink/[.06]'
        : 'grow-0 border-transparent hover:bg-ink/6'}"
    >
      <button
        onmousedown={(e) => open && e.preventDefault()}
        onclick={toggle}
        title={t("side.search")}
        class="group/s grid size-9 shrink-0 place-items-center text-fg"
      >
        <Search
          size={17}
          strokeWidth={1.9}
          class="opacity-70 will-change-transform transition-transform duration-300 ease-[cubic-bezier(.34,1.56,.64,1)] group-hover/s:-rotate-12"
        />
      </button>
      <input
        bind:this={input}
        bind:value={app.search}
        tabindex={open ? 0 : -1}
        onblur={onBlur}
        onkeydown={(e) => e.key === "Escape" && collapse()}
        placeholder={t("side.search")}
        spellcheck="false"
        autocomplete="off"
        class="h-full w-0 min-w-0 flex-1 bg-transparent text-[14px] text-fg outline-none placeholder:text-muted transition-opacity duration-200
          {open
          ? 'opacity-100 delay-100'
          : 'pointer-events-none opacity-0 duration-75'}"
      />
      {#if open && app.search}
        <button
          onmousedown={(e) => e.preventDefault()}
          onclick={collapse}
          class="grid size-8 shrink-0 place-items-center text-muted hover:text-fg"
        >
          <X size={15} />
        </button>
      {/if}
    </div>

    <div
      class="flex basis-0 items-center justify-between overflow-hidden transition-[flex-grow,padding,opacity,transform] duration-300 ease-[cubic-bezier(.22,1,.36,1)]
        {open
        ? 'pointer-events-none grow-0 translate-x-2 pl-0 opacity-0'
        : 'grow pl-[calc((100%-180px)/4)] opacity-100'}"
      inert={open}
    >
      <button
        onclick={openDir}
        title={t("nav.folder")}
        class="group grid size-9 shrink-0 place-items-center rounded-[10px] text-fg transition-colors hover:bg-ink/6"
      >
        <FolderOpen
          size={18}
          strokeWidth={1.9}
          class="opacity-70 will-change-transform transition-transform duration-300 ease-[cubic-bezier(.34,1.56,.64,1)] group-hover:-translate-y-0.5 group-hover:-rotate-6"
        />
      </button>
      <button
        onclick={() => togglePanel("logs")}
        title={t("nav.console")}
        class="group grid size-9 shrink-0 place-items-center rounded-[10px] text-fg transition-colors hover:bg-ink/6"
      >
        <Terminal
          size={18}
          strokeWidth={1.9}
          class="opacity-70 will-change-transform transition-transform duration-300 ease-[cubic-bezier(.34,1.56,.64,1)] group-hover:translate-x-0.5 group-hover:rotate-6"
        />
      </button>
      <button
        onclick={() => togglePanel("history")}
        title={t("nav.history")}
        class="group relative grid size-9 shrink-0 place-items-center rounded-[10px] text-fg transition-colors hover:bg-ink/6"
      >
        <History
          size={18}
          strokeWidth={1.9}
          class="opacity-70 will-change-transform transition-transform duration-500 ease-out group-hover:-rotate-45"
        />
        {#if live}
          <svg viewBox="0 0 36 36" class="pointer-events-none absolute inset-0 -rotate-90" transition:fade={{ duration: 200 }}>
            <circle cx="18" cy="18" r="16.25" fill="none" stroke-width="1.75" class="stroke-ink/10" />
            {#if progress > 0}
              <circle
                cx="18"
                cy="18"
                r="16.25"
                fill="none"
                stroke-width="1.75"
                stroke-linecap="round"
                stroke-dasharray={ring}
                stroke-dashoffset={ring * (1 - progress)}
                class="stroke-fg transition-[stroke-dashoffset] duration-300 ease-out"
              />
            {:else}
              <circle
                cx="18"
                cy="18"
                r="16.25"
                fill="none"
                stroke-width="1.75"
                stroke-linecap="round"
                stroke-dasharray="{ring * 0.22} {ring}"
                class="origin-center animate-spin stroke-fg/70 [animation-duration:1s]"
              />
            {/if}
          </svg>
        {:else if app.unseen}
          <span class="absolute top-1 right-1 size-2 rounded-full bg-ok"></span>
        {/if}
      </button>
      <button
        onclick={() => togglePanel("settings")}
        title={t("nav.settings")}
        class="group grid size-9 shrink-0 place-items-center rounded-[10px] text-fg transition-colors hover:bg-ink/6"
      >
        <Settings
          size={18}
          strokeWidth={1.9}
          class="opacity-70 will-change-transform transition-transform duration-500 ease-out group-hover:rotate-90"
        />
      </button>
    </div>
  </div>
</div>
