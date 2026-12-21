<script>
  import { fade } from "svelte/transition";
  import { onMount } from "svelte";
  import Folder from "@lucide/svelte/icons/folder";
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import Avatar from "./Avatar.svelte";
  import Select from "./Select.svelte";
  import Toggle from "./Toggle.svelte";
  import { app, openDir, pickDir, setDir, setOpenOnRecv, setOpenOnSend, setTray } from "./store.svelte.js";
  import { i18n, langs, setLang, t } from "./i18n.svelte.js";
  import { setTheme, theme, themes } from "./theme.svelte.js";

  const langOptions = langs.map(([value, label]) => ({ value, label }));
  const themeOptions = $derived(themes.map(name => ({ value: name, label: t("theme." + name) })));

  let autostart = $state(false);

  onMount(() => {
    isEnabled().then(v => (autostart = v)).catch(() => {});
  });

  async function setAutostart(v) {
    autostart = v;
    try {
      await (v ? enable() : disable());
    } catch (e) {
      autostart = !v;
      console.error(e);
    }
  }
</script>

{#snippet section(title)}
  <div class="mt-6 mb-2 px-1 text-[11.5px] font-semibold tracking-[.06em] text-muted uppercase">{title}</div>
{/snippet}

<div class="scroll-thin flex-1 overflow-y-auto px-5 pt-3 pb-4">
  <div class="flex items-center gap-3 rounded-2xl bg-ink/[.04] p-3.5">
    {#if app.me}
      <Avatar id={app.me.id} name={app.me.name} size={44} />
    {/if}
    <div class="min-w-0">
      <div class="truncate text-[15px] font-semibold">{app.me?.name ?? ""}</div>
      <div class="mt-0.5 text-[12px] text-muted select-text">SteamID: {app.me?.id ?? ""}</div>
    </div>
  </div>

  {@render section(t("set.general"))}
  <div class="rounded-2xl bg-ink/[.04] px-4 py-1">
    <div class="flex items-center justify-between gap-4 py-3">
      <div class="min-w-0">
        <div class="text-[14px] font-medium">{t("set.autostart")}</div>
        <div class="mt-0.5 text-[12px] text-muted">{t("set.autostartHint")}</div>
      </div>
      <Toggle checked={autostart} onchange={setAutostart} label={t("set.autostart")} />
    </div>
    <div class="flex items-center justify-between gap-4 py-3">
      <div class="min-w-0">
        <div class="text-[14px] font-medium">{t("set.tray")}</div>
        <div class="mt-0.5 text-[12px] text-muted">{t("set.trayHint")}</div>
      </div>
      <Toggle checked={app.tray} onchange={setTray} label={t("set.tray")} />
    </div>
  </div>
  <div class="mt-2.5 rounded-2xl bg-ink/[.04] px-4 py-1">
    <div class="flex items-center justify-between gap-4 py-3">
      <div class="min-w-0">
        <div class="text-[14px] font-medium">{t("set.openSend")}</div>
        <div class="mt-0.5 text-[12px] text-muted">{t("set.openSendHint")}</div>
      </div>
      <Toggle checked={app.openOnSend} onchange={setOpenOnSend} label={t("set.openSend")} />
    </div>
    <div class="flex items-center justify-between gap-4 py-3">
      <div class="min-w-0">
        <div class="text-[14px] font-medium">{t("set.openRecv")}</div>
        <div class="mt-0.5 text-[12px] text-muted">{t("set.openRecvHint")}</div>
      </div>
      <Toggle checked={app.openOnRecv} onchange={setOpenOnRecv} label={t("set.openRecv")} />
    </div>
  </div>

  {@render section(t("set.look"))}
  <div class="rounded-2xl bg-ink/[.04] px-4 py-1">
    <div class="flex items-center justify-between gap-4 py-2.5">
      <div class="text-[14px] font-medium">{t("set.lang")}</div>
      <Select value={i18n.lang} options={langOptions} onchange={setLang} />
    </div>
    <div class="flex items-center justify-between gap-4 py-2.5">
      <div class="text-[14px] font-medium">{t("set.theme")}</div>
      <Select value={theme.name} options={themeOptions} onchange={setTheme} />
    </div>
  </div>

  {@render section(t("set.dir"))}
  <div class="flex items-center gap-2 rounded-2xl bg-ink/[.04] py-1.5 pr-2.5 pl-1.5">
    <button
      onclick={openDir}
      title={t("set.open")}
      class="flex min-w-0 flex-1 items-center gap-3 rounded-xl px-2 py-1.5 text-left transition-colors hover:bg-ink/5"
    >
      <span class="grid size-8 shrink-0 place-items-center rounded-lg bg-ink/6 text-fg/75">
        <Folder size={16} strokeWidth={1.9} />
      </span>
      <span class="min-w-0">
        <span class="block truncate text-[13px]" title={app.dir}>{app.dir}</span>
        {#if app.dir !== app.defaultDir}
          <span
            role="button"
            tabindex="0"
            onclick={e => (e.stopPropagation(), setDir(app.defaultDir))}
            onkeydown={e => e.key === "Enter" && (e.stopPropagation(), setDir(app.defaultDir))}
            class="text-[12px] text-muted transition-colors hover:text-fg"
            transition:fade={{ duration: 120 }}
          >
            {t("set.reset")}
          </span>
        {/if}
      </span>
    </button>
    <button onclick={pickDir} class="h-8 shrink-0 rounded-lg bg-ink/6 px-3 text-[13px] font-medium transition-colors hover:bg-ink/10">
      {t("set.change")}
    </button>
  </div>

  {@render section(t("set.about"))}
  <div class="rounded-2xl bg-ink/[.04] px-4 py-1">
    <div class="flex items-center justify-between gap-4 py-3">
      <div class="text-[14px] font-medium">{t("set.version")}</div>
      <div class="text-[13px] text-muted select-text">{app.version}</div>
    </div>
  </div>
</div>
