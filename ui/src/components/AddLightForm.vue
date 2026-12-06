<script setup lang="ts">
import { computed, ref } from 'vue'
import { useLightsStore } from '../stores/lights'

const store = useLightsStore()
const ip = ref('')
const submitting = ref(false)

const isValid = computed(() =>
  /^(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)$/.test(ip.value.trim()),
)

async function submit() {
  if (!isValid.value || submitting.value) return

  submitting.value = true
  const added = await store.addLight(ip.value.trim())
  if (added) ip.value = ''
  submitting.value = false
}
</script>

<template>
  <form class="add-light" @submit.prevent="submit">
    <input
      v-model="ip"
      type="text"
      inputmode="decimal"
      placeholder="Bulb IP address"
      aria-label="Light IP address"
      :disabled="submitting"
    />
    <button type="submit" :disabled="!isValid || submitting">
      {{ submitting ? 'Adding...' : 'Add by IP' }}
    </button>
  </form>
</template>

<style scoped>
.add-light {
  display: flex;
  align-items: center;
  gap: 8px;
}
.add-light input {
  width: 150px;
  padding: 9px 12px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text-h);
  font-size: 14px;
}
.add-light button {
  padding: 10px 16px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text-h);
  cursor: pointer;
  font-weight: 600;
  font-size: 14px;
}
.add-light button:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent);
}
.add-light button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

@media (pointer: coarse) {
  .add-light {
    flex: 1 1 auto;
    min-width: 0;
  }
  .add-light input {
    /* 16px avoids iOS auto-zoom when focusing the field. */
    flex: 1 1 auto;
    width: auto;
    min-width: 120px;
    font-size: 16px;
    min-height: 44px;
  }
  .add-light button {
    min-height: 44px;
    font-size: 15px;
  }
}
</style>
