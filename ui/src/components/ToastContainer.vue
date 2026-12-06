<script setup lang="ts">
import { useLightsStore } from '../stores/lights'
import { computed, watch } from 'vue'

const store = useLightsStore()

// Errors take precedence over notices; each clears itself after a while.
const toast = computed(() =>
  store.error
    ? { kind: 'error', text: store.error }
    : store.notice
      ? { kind: 'notice', text: store.notice }
      : null,
)

let timeout: ReturnType<typeof setTimeout> | null = null

function dismiss() {
  store.error = null
  store.notice = null
}

watch(toast, (next) => {
  if (timeout) clearTimeout(timeout)
  timeout = next ? setTimeout(dismiss, next.kind === 'error' ? 5000 : 3000) : null
})
</script>

<template>
  <Transition name="toast">
    <div
      v-if="toast"
      class="toast"
      :class="toast.kind"
      :role="toast.kind === 'error' ? 'alert' : 'status'"
      @click="dismiss"
    >
      {{ toast.text }}
    </div>
  </Transition>
</template>

<style scoped>
.toast {
  position: fixed;
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  max-width: calc(100vw - 32px);
  color: white;
  padding: 10px 24px;
  border-radius: 8px;
  cursor: pointer;
  z-index: 100;
  box-shadow: 0 4px 12px rgba(0,0,0,0.2);
}
.toast.error {
  background: #ef4444;
}
.toast.notice {
  background: var(--accent);
}
.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.3s, transform 0.3s;
}
.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translateX(-50%) translateY(20px);
}
</style>
