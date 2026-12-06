<script setup lang="ts">
import { useLightsStore } from '../stores/lights'

const store = useLightsStore()
</script>

<template>
  <button class="discover-btn" @click="store.discover()" :disabled="store.loading">
    {{ store.loading ? 'Scanning...' : 'Discover Lights' }}
  </button>
</template>

<style scoped>
.discover-btn {
  padding: 10px 24px;
  border-radius: 8px;
  border: 1px solid var(--accent-border);
  background: var(--accent-bg);
  color: var(--accent);
  cursor: pointer;
  font-weight: 600;
  font-size: 14px;
  transition: background 0.2s;
}
.discover-btn:hover {
  background: var(--accent);
  color: white;
}
.discover-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

@media (pointer: coarse) {
  .discover-btn {
    min-height: 44px;
    font-size: 15px;
  }
}
</style>
