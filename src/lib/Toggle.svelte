<script>
  let { checked, onchange, disabled = false, label = "" } = $props();
</script>

<button
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={() => onchange(!checked)}
  class="relative h-6 w-10 shrink-0 rounded-full transition-colors duration-300 ease-[cubic-bezier(.4,0,.2,1)] disabled:opacity-50
    {checked ? 'bg-accent' : 'bg-ink/20'}"
>
  <span
    class="absolute top-1 left-1 size-4 rounded-full shadow-sm will-change-transform transition-[translate,background-color] duration-300 ease-[cubic-bezier(.4,0,.2,1)]
      {checked ? 'translate-x-4 bg-on-accent' : 'translate-x-0 bg-white'}"
  ></span>
</button>
