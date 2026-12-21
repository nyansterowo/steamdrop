<script>
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
  import Sidebar from "./lib/Sidebar.svelte";
  import FilesTable from "./lib/FilesTable.svelte";
  import AskOverlay from "./lib/AskOverlay.svelte";
  import SidePanel from "./lib/SidePanel.svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import PickFriend from "./lib/PickFriend.svelte";
  import Avatar from "./lib/Avatar.svelte";
  import Connecting from "./lib/Connecting.svelte";
  import { app, netPhase, sendFiles, start, syncTexts } from "./lib/store.svelte.js";
  import { i18n, t } from "./lib/i18n.svelte.js";

  onMount(start);

  $effect(() => {
    i18n.lang;
    syncTexts();
  });

  const target = $derived(app.friends.find(f => f.id === app.selected));
  const ready = $derived(!!(app.selected && app.files.length));
  const phase = $derived(netPhase());
  const view = $derived(phase === "wait" ? "wait" : target ? "friend" : phase === "err" ? "err" : "pick");
</script>

<div class="flex h-full flex-col">
  <TitleBar />
  <div class="flex min-h-0 flex-1">
    <Sidebar />

    <main class="flex min-w-0 flex-1 flex-col">
      <div class="scroll-thin flex flex-1 flex-col overflow-y-auto px-[26px] pt-[22px] pb-[26px]">
        <div class="grid flex-1 grid-cols-1 grid-rows-1">
        {#if view === "wait" || view === "err"}
          <Connecting err={view === "err"} />
        {:else if view === "friend"}
          {#key target.id}
          <div class="col-start-1 row-start-1 flex min-h-[320px] flex-col overflow-hidden rounded-2xl border border-ink/8 p-1.5" in:fade={{ duration: 220, delay: 60 }} out:fade={{ duration: 160 }}>
            <div class="flex shrink-0 items-center gap-3 px-3 pt-2.5 pb-4">
              <div class="flex min-w-0 flex-1 items-center gap-3">
                  <Avatar id={target.id} name={target.name} size={44} />
                  <div class="min-w-0">
                    <div class="truncate text-[20px] leading-tight font-semibold">{target.name}</div>
                    <div class="mt-0.5 flex items-center gap-1.5 text-[12.5px] {target.online ? 'text-ok' : 'text-muted'}">
                      <span class="size-2 rounded-full {target.online ? 'bg-ok' : 'bg-muted/60'}"></span>
                      {t("status." + target.status)}
                    </div>
                  </div>
              </div>

              <button
                onclick={sendFiles}
                disabled={!ready}
                class="flex h-9 shrink-0 items-center gap-1.5 rounded-[10px] pr-3.5 pl-4 text-[13.5px] font-semibold transition
                  {ready ? 'bg-accent text-on-accent hover:bg-accent-hi active:scale-[.98]' : 'cursor-default bg-accent-dim text-on-dim'}"
              >
                {t("send.button")}
                <ArrowUpRight size={16} strokeWidth={2.2} />
              </button>
            </div>

            <FilesTable />
          </div>
          {/key}
        {:else}
          <PickFriend />
        {/if}
        </div>
      </div>
    </main>
  </div>
</div>

<SidePanel />
<AskOverlay />
