<script setup lang="ts">
import { computed, onUnmounted, shallowRef, watch } from 'vue'
import type { LightInfo, SceneInfo, SetLightRequest } from '../types'
import { hexToRgb, kelvinToRgb, rgbCss, rgbToHex, type Rgb } from '../lib/color'
import { throttled, type Throttled } from '../lib/throttle'
import ColorPicker from './ColorPicker.vue'
import ForgetButton from './ForgetButton.vue'
import LightName from './LightName.vue'
import PowerSwitch from './PowerSwitch.vue'
import RangeSlider from './RangeSlider.vue'

const props = withDefaults(
  defineProps<{ light: LightInfo; pending?: boolean; scenes?: SceneInfo[] }>(),
  { pending: false, scenes: () => [] },
)
const emit = defineEmits<{
  update: [id: string, state: SetLightRequest]
  rename: [id: string, name: string | null]
  remove: [id: string]
}>()

const KELVIN_MIN = 2200
const KELVIN_MAX = 6500
// Cozy (6) is a calm, static default for the first switch into scene mode.
const DEFAULT_SCENE = 6

type Mode = 'color' | 'temp' | 'scene'
const mode = computed<Mode | null>(() => {
  const current = props.light.color_mode
  return current === 'color' || current === 'temp' || current === 'scene' ? current : null
})

const sceneName = computed(
  () => props.scenes.find((scene) => scene.id === props.light.scene)?.name ?? 'Scene',
)

// --- Drafts --------------------------------------------------------------
// What the user is dragging right now. The controls follow these instead of
// the last server state, and are cleared once the drag has ended and the
// light's newest command has settled.
const brightnessDraft = shallowRef<number | null>(null)
const kelvinDraft = shallowRef<number | null>(null)
const colorDraft = shallowRef<string | null>(null)
const dragging = shallowRef(false)

function clearDrafts() {
  brightnessDraft.value = null
  kelvinDraft.value = null
  colorDraft.value = null
}

const serverHex = computed(() =>
  rgbToHex({ r: props.light.r ?? 255, g: props.light.g ?? 255, b: props.light.b ?? 255 }),
)
const hexColor = computed(() => colorDraft.value ?? serverHex.value)
const brightness = computed(() => brightnessDraft.value ?? props.light.brightness ?? 100)
const kelvin = computed(() => kelvinDraft.value ?? props.light.kelvin ?? 4000)

// --- Pending -------------------------------------------------------------
// The pending look appears only once a command has taken longer than this,
// and stays on for the whole drag. Fast replies between throttled sends would
// otherwise switch it on and off several times a second.
const PENDING_DELAY_MS = 300
const showPending = shallowRef(false)
let pendingTimer: ReturnType<typeof setTimeout> | undefined

watch(
  () => props.pending,
  (pending) => {
    clearTimeout(pendingTimer)
    if (pending) {
      if (!showPending.value) {
        pendingTimer = setTimeout(() => (showPending.value = true), PENDING_DELAY_MS)
      }
    } else if (!dragging.value) {
      showPending.value = false
      clearDrafts()
    }
  },
)

/** Whether the current drag has sent a command yet. */
let sentInDrag = false

/**
 * Ends a drag: sends the final value, if any. A send settles through the
 * pending watcher when its reply lands (props.pending only updates on the next
 * render, so it cannot be checked here: a swatch click sends and ends in the
 * same tick). With nothing sent and nothing in flight, settle now.
 */
function endDrag(sender: Pick<Throttled<unknown>, 'flush'>) {
  const sent = sender.flush() || sentInDrag
  sentInDrag = false
  dragging.value = false
  if (!sent && !props.pending) {
    clearTimeout(pendingTimer)
    showPending.value = false
    clearDrafts()
  }
}

// --- Sending -------------------------------------------------------------
function send(state: SetLightRequest) {
  if (dragging.value) sentInDrag = true
  emit('update', props.light.id, state)
}

// Color, temperature and scene commands carry the current brightness, so the
// server can skip reading it from the bulb first.
function withBrightness(state: SetLightRequest): SetLightRequest {
  const dimming = brightnessDraft.value ?? props.light.brightness
  return dimming === null ? state : { ...state, dimming }
}

const sendBrightness = throttled((dimming: number) => send({ dimming }))
const sendKelvin = throttled((value: number) => send(withBrightness({ kelvin: value })))
const sendColor = throttled((hex: string) => send(withBrightness(hexToRgb(hex))))

onUnmounted(() => {
  sendBrightness.cancel()
  sendKelvin.cancel()
  sendColor.cancel()
  clearTimeout(pendingTimer)
})

function onBrightness(value: number) {
  dragging.value = true
  brightnessDraft.value = value
  sendBrightness.push(value)
}

function onKelvin(value: number) {
  dragging.value = true
  kelvinDraft.value = value
  sendKelvin.push(value)
}

function onColor(hex: string) {
  dragging.value = true
  colorDraft.value = hex
  sendColor.push(hex)
}

const canControl = computed(() => props.light.reachable && !props.pending)

function togglePower() {
  if (!canControl.value) return
  send({ on: !props.light.emitting })
}

function selectMode(next: Mode) {
  if (next === mode.value) return
  if (next === 'color') send(withBrightness({ r: 255, g: 255, b: 255 }))
  else if (next === 'temp') send(withBrightness({ kelvin: 4000 }))
  else setScene(props.light.scene ?? DEFAULT_SCENE)
}

function setScene(scene: number) {
  send(withBrightness({ scene }))
}

function onSceneChange(event: Event) {
  setScene(Number((event.target as HTMLSelectElement).value))
}

const modes = computed(() => {
  const list: { id: Mode; label: string }[] = [
    { id: 'temp', label: 'White' },
    { id: 'color', label: 'Color' },
  ]
  if (props.scenes.length > 0) list.push({ id: 'scene', label: 'Scene' })
  return list
})

// --- Look ----------------------------------------------------------------
/** The color the bulb is giving off, or null when it is dark. */
const lightRgb = computed<Rgb | null>(() => {
  if (!props.light.reachable || !props.light.emitting) return null
  if (mode.value === 'color') return hexToRgb(hexColor.value)
  if (mode.value === 'temp' || props.light.kelvin !== null) return kelvinToRgb(kelvin.value)
  return { r: 255, g: 214, b: 160 }
})

const cardStyle = computed(() => {
  const rgb = lightRgb.value
  if (!rgb) return {}
  // Stronger glow for a brighter bulb, but never invisible at 10%.
  const strength = 0.12 + (brightness.value / 100) * 0.28
  return { '--glow': rgbCss(rgb, strength), '--bulb': rgbCss(rgb) }
})

const temperatureTrack = `linear-gradient(90deg, ${rgbCss(kelvinToRgb(KELVIN_MIN))}, ${rgbCss(
  kelvinToRgb(4500),
)}, ${rgbCss(kelvinToRgb(KELVIN_MAX))})`

const brightnessTrack = computed(() => {
  const rgb = lightRgb.value ?? { r: 255, g: 214, b: 160 }
  return `linear-gradient(90deg, ${rgbCss(rgb, 0.12)}, ${rgbCss(rgb)})`
})

// --- Text ----------------------------------------------------------------
const fallbackName = computed(() => props.light.ip ?? props.light.id)
const title = computed(() => props.light.name ?? fallbackName.value)

const statusText = computed(() => {
  if (!props.light.reachable) return null
  if (!props.light.emitting) return 'Off'
  if (mode.value === 'scene') return sceneName.value
  if (mode.value === 'color') return 'Color'
  if (mode.value === 'temp') return `White · ${kelvin.value}K`
  return 'On'
})

/** Address (when the name is not already the address) and status. */
const subtitle = computed(() => {
  const parts: string[] = []
  if (props.light.ip === null) parts.push('No address')
  else if (props.light.name !== null) parts.push(props.light.ip)
  if (statusText.value) parts.push(statusText.value)
  return parts.join(' · ')
})

const offlineHint = computed(() =>
  props.light.ip === null
    ? 'Another bulb now uses its last address. Discover finds it again once it is back online.'
    : 'Not responding. Check that it has power at the wall switch.',
)

const showControls = computed(() => props.light.reachable && props.light.emitting)
</script>

<template>
  <article
    class="light-card"
    :class="{ lit: lightRgb !== null, unreachable: !light.reachable, pending: showPending }"
    :style="cardStyle"
    :aria-busy="showPending || undefined"
  >
    <header class="head">
      <button
        class="bulb"
        type="button"
        :disabled="!canControl"
        :aria-label="light.emitting ? `Turn ${title} off` : `Turn ${title} on`"
        @click="togglePower"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path
            class="bulb-glass"
            d="M12 2.5a6.5 6.5 0 0 0-3.9 11.7c.6.5.9 1.1.9 1.8v.5h6v-.5c0-.7.3-1.3.9-1.8A6.5 6.5 0 0 0 12 2.5z"
          />
          <path class="bulb-base" d="M9.5 18.5h5M10 21h4" />
        </svg>
      </button>
      <div class="title">
        <LightName
          :name="light.name"
          :fallback="fallbackName"
          @rename="(name) => emit('rename', light.id, name)"
        />
        <div class="subtitle">
          <span v-if="!light.reachable" class="offline-badge">Offline</span>
          <span class="subtitle-text">{{ subtitle }}</span>
        </div>
      </div>
      <PowerSwitch
        :on="light.emitting"
        :disabled="!canControl"
        :label="`${title} power`"
        @toggle="togglePower"
      />
    </header>

    <div v-if="showControls" class="body">
      <div class="segmented" role="group" aria-label="Mode">
        <button
          v-for="option in modes"
          :key="option.id"
          class="segment"
          type="button"
          :aria-pressed="mode === option.id"
          @click="selectMode(option.id)"
        >
          {{ option.label }}
        </button>
      </div>

      <RangeSlider
        v-if="mode === 'temp'"
        label="Temperature"
        :display="`${kelvin}K`"
        :value="kelvin"
        :min="KELVIN_MIN"
        :max="KELVIN_MAX"
        :step="50"
        :track="temperatureTrack"
        @input="onKelvin"
        @commit="endDrag(sendKelvin)"
      />

      <ColorPicker
        v-else-if="mode === 'color'"
        :value="hexColor"
        @input="onColor"
        @commit="endDrag(sendColor)"
      />

      <select
        v-else-if="mode === 'scene'"
        class="scene-select"
        :value="light.scene ?? ''"
        aria-label="Scene"
        @change="onSceneChange"
      >
        <option v-if="light.scene === null" value="" disabled>Choose a scene</option>
        <option v-for="scene in scenes" :key="scene.id" :value="scene.id">
          {{ scene.name }}
        </option>
      </select>

      <RangeSlider
        label="Brightness"
        :display="`${brightness}%`"
        :value="brightness"
        :min="10"
        :max="100"
        :track="brightnessTrack"
        @input="onBrightness"
        @commit="endDrag(sendBrightness)"
      />
    </div>
    <p v-else-if="!light.reachable" class="hint">{{ offlineHint }}</p>

    <footer class="foot">
      <ForgetButton @forget="emit('remove', light.id)" />
    </footer>
  </article>
</template>

<style scoped>
.light-card {
  --glow: transparent;
  --bulb: #6b7280;
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 16px 16px 8px;
  border: 1px solid var(--border);
  border-radius: 16px;
  background:
    radial-gradient(120% 90% at 0% 0%, var(--glow), transparent 60%),
    var(--surface);
  transition:
    border-color 0.2s,
    background 0.3s;
}
.light-card.unreachable {
  border-style: dashed;
}
/* A command is in flight: the border and bulb pulse until it settles. */
.light-card.pending {
  border-color: var(--accent-border);
}
.light-card.pending .bulb {
  animation: pending-pulse 1s ease-in-out infinite;
}
@keyframes pending-pulse {
  50% {
    opacity: 0.45;
  }
}

.head {
  display: flex;
  align-items: center;
  gap: 12px;
}
.bulb {
  display: grid;
  place-items: center;
  flex: none;
  width: 48px;
  height: 48px;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: 50%;
  background: var(--bg);
  cursor: pointer;
  transition:
    background 0.2s,
    box-shadow 0.3s;
}
.bulb:disabled {
  cursor: not-allowed;
}
.bulb:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.bulb svg {
  width: 28px;
  height: 28px;
}
.bulb-glass {
  fill: none;
  stroke: var(--text);
  stroke-width: 1.5;
  transition: fill 0.2s;
}
.bulb-base {
  fill: none;
  stroke: var(--text);
  stroke-width: 1.5;
  stroke-linecap: round;
}
.lit .bulb {
  border-color: transparent;
  background: var(--glow);
  box-shadow: 0 0 24px var(--glow);
}
.lit .bulb-glass {
  fill: var(--bulb);
  stroke: var(--bulb);
}

.title {
  flex: 1;
  min-width: 0;
}
.subtitle {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 2px;
  font-size: 12px;
  color: var(--text);
}
.subtitle-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.offline-badge {
  flex: none;
  padding: 1px 6px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--danger) 15%, transparent);
  color: var(--danger);
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.04em;
}

.body {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.segmented {
  display: flex;
  padding: 3px;
  border-radius: 10px;
  background: var(--bg);
  box-shadow: inset 0 0 0 1px var(--border);
}
.segment {
  flex: 1;
  padding: 6px 0;
  border: none;
  border-radius: 8px;
  background: none;
  color: var(--text);
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}
.segment:hover {
  color: var(--text-h);
}
.segment[aria-pressed='true'] {
  background: var(--accent);
  color: #fff;
}
.segment:focus-visible,
.scene-select:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.scene-select {
  width: 100%;
  padding: 8px 10px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg);
  color: var(--text-h);
  font: inherit;
  font-size: 14px;
}
.hint {
  margin: 0;
  font-size: 13px;
  line-height: 1.4;
  color: var(--text);
}
.foot {
  display: flex;
  justify-content: flex-end;
  margin-top: auto;
}

@media (prefers-reduced-motion: reduce) {
  .light-card,
  .bulb,
  .bulb-glass {
    transition: none;
  }
  .light-card.pending .bulb {
    animation: none;
  }
}
@media (pointer: coarse) {
  .bulb {
    width: 52px;
    height: 52px;
  }
  .segment {
    min-height: 40px;
    font-size: 14px;
  }
  .scene-select {
    min-height: 44px;
    font-size: 16px;
  }
}
</style>
