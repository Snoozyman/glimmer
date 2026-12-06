<script setup lang="ts">
import { useUpdatesStore } from '../stores/updates'
import { openExternal } from '../lib/openExternal'

const updates = useUpdatesStore()
</script>

<template>
  <div v-if="updates.available" class="banner" role="status">
    <span>Glimmer {{ updates.available.version }} is available.</span>
    <div class="buttons">
      <button type="button" class="primary" @click="openExternal(updates.available.url)">
        Download
      </button>
      <button type="button" @click="updates.dismiss()">Not now</button>
    </div>
  </div>
</template>

<style scoped>
.banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 20px;
  padding: 12px 16px;
  border: 1px solid var(--accent-border, var(--border));
  border-radius: 12px;
  background: var(--accent-bg);
  color: var(--text-h);
  font-size: 14px;
}
.buttons {
  display: flex;
  gap: 8px;
}
button {
  padding: 8px 14px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg);
  color: var(--text-h);
  font-weight: 600;
  font-size: 14px;
  cursor: pointer;
}
button.primary {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--bg);
}
button:hover {
  filter: brightness(1.1);
}
@media (pointer: coarse) {
  button {
    min-height: 44px;
  }
}
</style>
