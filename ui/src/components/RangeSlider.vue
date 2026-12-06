<script setup lang="ts">
/**
 * A labelled range input with a custom track, such as a warm-to-cool
 * gradient. Emits `input` while dragging and `commit` when the drag ends.
 */
defineProps<{
  value: number
  min: number
  max: number
  step?: number
  /** Accessible name. */
  label: string
  /** Text shown next to the slider, such as "70%". */
  display: string
  /** CSS background for the track. */
  track: string
}>()

const emit = defineEmits<{
  input: [value: number]
  commit: []
}>()

function onInput(event: Event) {
  emit('input', Number((event.target as HTMLInputElement).value))
}
</script>

<template>
  <label class="range">
    <span class="range-label">{{ label }}</span>
    <input
      class="range-input"
      type="range"
      :min="min"
      :max="max"
      :step="step ?? 1"
      :value="value"
      :style="{ '--track': track }"
      @input="onInput"
      @change="emit('commit')"
    />
    <span class="range-value">{{ display }}</span>
  </label>
</template>

<style scoped>
.range {
  display: grid;
  grid-template-columns: 1fr auto;
  grid-template-areas:
    'label value'
    'input input';
  align-items: baseline;
  row-gap: 6px;
  width: 100%;
}
.range-label {
  grid-area: label;
  font-size: 12px;
  color: var(--text);
}
.range-value {
  grid-area: value;
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--text-h);
}
.range-input {
  grid-area: input;
  appearance: none;
  -webkit-appearance: none;
  width: 100%;
  height: 22px;
  margin: 0;
  background: transparent;
  cursor: pointer;
}
.range-input::-webkit-slider-runnable-track {
  height: 8px;
  border-radius: 999px;
  background: var(--track);
  box-shadow: inset 0 0 0 1px var(--border);
}
.range-input::-moz-range-track {
  height: 8px;
  border-radius: 999px;
  background: var(--track);
  box-shadow: inset 0 0 0 1px var(--border);
}
.range-input::-webkit-slider-thumb {
  -webkit-appearance: none;
  width: 20px;
  height: 20px;
  margin-top: -6px;
  border-radius: 50%;
  border: 3px solid #fff;
  background: var(--accent);
  box-shadow: 0 1px 4px rgb(0 0 0 / 0.35);
}
.range-input::-moz-range-thumb {
  width: 14px;
  height: 14px;
  border-radius: 50%;
  border: 3px solid #fff;
  background: var(--accent);
  box-shadow: 0 1px 4px rgb(0 0 0 / 0.35);
}
.range-input:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
  border-radius: 999px;
}

@media (pointer: coarse) {
  .range-input {
    height: 36px;
  }
  .range-input::-webkit-slider-thumb {
    width: 28px;
    height: 28px;
    margin-top: -10px;
  }
  .range-input::-moz-range-thumb {
    width: 22px;
    height: 22px;
  }
}
</style>
