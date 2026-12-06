<script setup lang="ts">
/**
 * Preset swatches plus a custom color. A swatch sends at once; the custom
 * picker emits `input` while it is dragged and `commit` when it closes.
 */
defineProps<{ value: string }>()

const emit = defineEmits<{
  input: [hex: string]
  commit: []
}>()

const PRESETS = [
  { name: 'Red', hex: '#ff2a1a' },
  { name: 'Orange', hex: '#ff7a00' },
  { name: 'Amber', hex: '#ffc400' },
  { name: 'Green', hex: '#2bd94a' },
  { name: 'Cyan', hex: '#00d5ff' },
  { name: 'Blue', hex: '#2a5cff' },
  { name: 'Purple', hex: '#9b3bff' },
  { name: 'Pink', hex: '#ff3fa4' },
]

function pick(hex: string) {
  emit('input', hex)
  emit('commit')
}

function onCustom(event: Event) {
  emit('input', (event.target as HTMLInputElement).value)
}
</script>

<template>
  <div class="colors" role="group" aria-label="Color">
    <button
      v-for="preset in PRESETS"
      :key="preset.hex"
      class="swatch"
      :class="{ selected: preset.hex === value.toLowerCase() }"
      type="button"
      :title="preset.name"
      :aria-label="preset.name"
      :aria-pressed="preset.hex === value.toLowerCase()"
      :style="{ backgroundColor: preset.hex }"
      @click="pick(preset.hex)"
    />
    <label class="swatch custom" title="Custom color" :style="{ backgroundColor: value }">
      <input
        class="custom-input"
        type="color"
        :value="value"
        aria-label="Custom color"
        @input="onCustom"
        @change="emit('commit')"
      />
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M8 3v10M3 8h10" stroke="#fff" stroke-width="2" stroke-linecap="round" />
      </svg>
    </label>
  </div>
</template>

<style scoped>
.colors {
  display: grid;
  grid-template-columns: repeat(9, 1fr);
  gap: 6px;
  width: 100%;
}
.swatch {
  position: relative;
  aspect-ratio: 1;
  width: 100%;
  padding: 0;
  border: none;
  border-radius: 50%;
  cursor: pointer;
  box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.15);
  transition: transform 0.1s;
}
.swatch:hover {
  transform: scale(1.1);
}
.swatch.selected {
  box-shadow:
    0 0 0 2px var(--surface),
    0 0 0 4px var(--text-h);
}
.swatch:focus-visible,
.custom:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 3px;
}
.custom {
  display: grid;
  place-items: center;
  background-image: conic-gradient(red, yellow, lime, cyan, blue, magenta, red);
}
.custom svg {
  width: 55%;
  height: 55%;
  filter: drop-shadow(0 0 1px rgb(0 0 0 / 0.6));
}
.custom-input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: 0;
  cursor: pointer;
}
@media (prefers-reduced-motion: reduce) {
  .swatch {
    transition: none;
  }
}
</style>
