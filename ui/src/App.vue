<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue'
import { useLightsStore } from './stores/lights'
import AddLightForm from './components/AddLightForm.vue'
import LightCard from './components/LightCard.vue'
import DiscoverButton from './components/DiscoverButton.vue'
import ToastContainer from './components/ToastContainer.vue'
import UpdateBanner from './components/UpdateBanner.vue'
import AppFooter from './components/AppFooter.vue'
import { useUpdatesStore } from './stores/updates'
import type { SetLightRequest } from './types'

const store = useLightsStore()
const updates = useUpdatesStore()

// Bulbs change outside this app (wall switches, the WiZ app, other clients),
// so re-read them while the page is visible and as soon as it comes back.
const REFRESH_INTERVAL_MS = 10_000
let timer: ReturnType<typeof setInterval> | undefined

function startPolling() {
  if (timer === undefined) timer = setInterval(() => store.refresh(), REFRESH_INTERVAL_MS)
}

function stopPolling() {
  clearInterval(timer)
  timer = undefined
}

function onVisibilityChange() {
  if (document.visibilityState === 'visible') {
    store.refresh()
    startPolling()
    // Does nothing unless switched on and a day has passed since the last check.
    updates.check()
  } else {
    stopPolling()
  }
}

function onFocus() {
  store.refresh()
}

onMounted(() => {
  store.loadLights()
  updates.check()
  if (document.visibilityState === 'visible') startPolling()
  document.addEventListener('visibilitychange', onVisibilityChange)
  window.addEventListener('focus', onFocus)
})

onUnmounted(() => {
  stopPolling()
  document.removeEventListener('visibilitychange', onVisibilityChange)
  window.removeEventListener('focus', onFocus)
})

function handleUpdate(id: string, state: SetLightRequest) {
  store.updateLight(id, state)
}

function handleRename(id: string, name: string | null) {
  store.renameLight(id, name)
}

function handleRemove(id: string) {
  store.removeLight(id)
}

const reachable = computed(() => [...store.lights.values()].filter((light) => light.reachable))
const anyOn = computed(() => reachable.value.some((light) => light.emitting))
const anyOff = computed(() => reachable.value.some((light) => !light.emitting))
</script>

<template>
  <div class="app">
    <header>
      <h1>Glimmer</h1>
      <div class="actions">
        <div v-if="reachable.length > 1" class="all-buttons" role="group" aria-label="All lights">
          <button type="button" :disabled="!anyOff" @click="store.setAll(true)">All on</button>
          <button type="button" :disabled="!anyOn" @click="store.setAll(false)">All off</button>
        </div>
        <AddLightForm />
        <DiscoverButton />
      </div>
    </header>
    <UpdateBanner />
    <main>
      <div v-if="store.loading && store.lights.size === 0" class="loading">
        Loading...
      </div>
      <div v-else-if="store.lights.size === 0" class="empty">
        No lights yet. Discover your network or add a bulb by IP.
      </div>
      <div v-else class="grid">
        <LightCard
          v-for="[id, light] in store.lights"
          :key="id"
          :light="light"
          :pending="store.pending.has(id)"
          :scenes="store.scenes"
          @update="handleUpdate"
          @rename="handleRename"
          @remove="handleRemove"
        />
      </div>
    </main>
    <AppFooter />
    <ToastContainer />
  </div>
</template>

<style scoped>
.app {
  max-width: 960px;
  margin: 0 auto;
  padding:
    max(24px, env(safe-area-inset-top))
    max(24px, env(safe-area-inset-right))
    max(24px, env(safe-area-inset-bottom))
    max(24px, env(safe-area-inset-left));
}
header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
  margin-bottom: 32px;
  flex-wrap: wrap;
}
h1 {
  margin: 0;
}
.actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.all-buttons {
  display: flex;
}
.all-buttons button {
  padding: 10px 16px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text-h);
  cursor: pointer;
  font-weight: 600;
  font-size: 14px;
}
.all-buttons button:first-child {
  border-radius: 8px 0 0 8px;
}
.all-buttons button:last-child {
  border-left: none;
  border-radius: 0 8px 8px 0;
}
.all-buttons button:hover:not(:disabled) {
  background: var(--accent-bg);
  color: var(--accent);
}
.all-buttons button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
@media (pointer: coarse) {
  .all-buttons button {
    min-height: 44px;
  }
}
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 16px;
}
.loading,
.empty {
  text-align: center;
  padding: 48px;
  color: var(--text);
}

@media (max-width: 600px) {
  .app {
    padding:
      max(16px, env(safe-area-inset-top))
      max(16px, env(safe-area-inset-right))
      max(16px, env(safe-area-inset-bottom))
      max(16px, env(safe-area-inset-left));
  }
  header {
    margin-bottom: 20px;
  }
  .grid {
    grid-template-columns: 1fr;
  }
}
</style>
