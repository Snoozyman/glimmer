<script setup lang="ts">
defineProps<{
  on: boolean
  disabled?: boolean
  /** Accessible name, such as "Desk power". */
  label: string
}>()

const emit = defineEmits<{ toggle: [] }>()
</script>

<template>
  <button
    class="switch"
    type="button"
    role="switch"
    :aria-checked="on"
    :aria-label="label"
    :disabled="disabled"
    @click="emit('toggle')"
  >
    <span class="knob" />
  </button>
</template>

<style scoped>
.switch {
  position: relative;
  flex: none;
  width: 46px;
  height: 26px;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--border);
  cursor: pointer;
  transition:
    background 0.2s,
    border-color 0.2s;
}
.switch[aria-checked='true'] {
  background: var(--accent);
  border-color: var(--accent);
}
.switch:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}
.switch:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.knob {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 3px rgb(0 0 0 / 0.3);
  transition: transform 0.2s;
}
.switch[aria-checked='true'] .knob {
  transform: translateX(20px);
}
@media (prefers-reduced-motion: reduce) {
  .switch,
  .knob {
    transition: none;
  }
}
@media (pointer: coarse) {
  .switch {
    width: 56px;
    height: 32px;
  }
  .knob {
    width: 26px;
    height: 26px;
  }
  .switch[aria-checked='true'] .knob {
    transform: translateX(24px);
  }
}
</style>
