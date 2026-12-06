<script setup lang="ts">
import { onUnmounted, shallowRef } from 'vue'

/**
 * Forget asks for a second click instead of window.confirm, which some
 * webviews (WKWebView without a dialog handler) answer with Cancel.
 */
const emit = defineEmits<{ forget: [] }>()

const CONFIRM_WINDOW_MS = 4000
const confirming = shallowRef(false)
let timer: ReturnType<typeof setTimeout> | undefined

function onClick() {
  clearTimeout(timer)
  if (confirming.value) {
    confirming.value = false
    emit('forget')
    return
  }
  confirming.value = true
  timer = setTimeout(() => (confirming.value = false), CONFIRM_WINDOW_MS)
}

onUnmounted(() => clearTimeout(timer))
</script>

<template>
  <button class="forget" :class="{ confirming }" type="button" @click="onClick">
    {{ confirming ? 'Click again to forget' : 'Forget' }}
  </button>
</template>

<style scoped>
.forget {
  padding: 4px 8px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: none;
  color: var(--text);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}
.forget:hover {
  color: var(--danger);
}
.forget.confirming {
  border-color: var(--danger);
  color: var(--danger);
  font-weight: 600;
}
@media (pointer: coarse) {
  .forget {
    min-height: 44px;
    padding: 10px 12px;
    font-size: 14px;
  }
}
</style>
