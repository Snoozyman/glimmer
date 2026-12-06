<script setup lang="ts">
import { computed } from 'vue'
import PowerSwitch from './PowerSwitch.vue'
import { CURRENT_VERSION, useUpdatesStore } from '../stores/updates'

const updates = useUpdatesStore()

const status = computed(() => {
  if (!updates.enabled) return 'Off. Glimmer talks only to your bulbs.'
  if (updates.checking) return 'Checking…'
  if (updates.failed) return 'Could not reach GitHub; will try again later.'
  if (updates.upToDate) return 'Up to date. Checks GitHub once a day.'
  return 'Checks GitHub once a day.'
})
</script>

<template>
  <footer>
    <span class="version">Glimmer {{ CURRENT_VERSION }}</span>
    <div class="updates">
      <PowerSwitch
        :on="updates.enabled"
        label="Check for updates"
        @toggle="updates.setEnabled(!updates.enabled)"
      />
      <div class="text">
        <span class="title">Check for updates</span>
        <span class="status">{{ status }}</span>
      </div>
    </div>
  </footer>
</template>

<style scoped>
footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
  margin-top: 40px;
  padding-top: 20px;
  border-top: 1px solid var(--border);
  font-size: 13px;
  color: var(--text);
}
.version {
  font-variant-numeric: tabular-nums;
}
.updates {
  display: flex;
  align-items: center;
  gap: 10px;
}
.text {
  display: flex;
  flex-direction: column;
}
.title {
  color: var(--text-h);
  font-weight: 600;
}
</style>
