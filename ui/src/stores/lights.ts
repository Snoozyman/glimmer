import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { LightInfo, SceneInfo, SetLightRequest } from '../types'
import {
  addLight as apiAddLight,
  discoverLights,
  getLights,
  getScenes,
  removeLight as apiRemoveLight,
  renameLight as apiRenameLight,
  setLight as apiSetLight,
} from '../api'

function displayName(light: LightInfo): string {
  return (light.name ?? light.ip ?? light.id).toLowerCase()
}

function sortedMap(lights: Map<string, LightInfo>): Map<string, LightInfo> {
  return new Map(
    [...lights.entries()].sort(([, a], [, b]) => displayName(a).localeCompare(displayName(b))),
  )
}

export const useLightsStore = defineStore('lights', () => {
  /** Known lights by id (MAC once known, otherwise IP). */
  const lights = ref<Map<string, LightInfo>>(new Map())
  const loading = ref(false)
  const error = ref<string | null>(null)

  // Bumped when every local change starts and again when it ends. A background
  // refresh that overlapped a change may carry state from before it, so its
  // result is dropped instead of overwriting the change.
  let generation = 0
  let refreshing = false

  /** Short informational message, such as the result of Discover. */
  const notice = ref<string | null>(null)
  /** Preset scenes, loaded once from the server. */
  const scenes = ref<SceneInfo[]>([])
  /** Ids of lights with a command in flight. */
  const pending = ref<Set<string>>(new Set())
  const latestSeq = new Map<string, number>()

  function setPending(id: string, on: boolean) {
    const next = new Set(pending.value)
    if (on) next.add(id)
    else next.delete(id)
    pending.value = next
  }

  /**
   * Stores a light the server returned for `requestedId`. A light's id changes
   * once, from its IP to its MAC, when the MAC is learned; the old key is
   * dropped then. So is any other entry for the same bulb or address.
   */
  function put(requestedId: string, light: LightInfo) {
    const map = new Map(lights.value)
    for (const [key, other] of map) {
      const sameBulb = key === requestedId || (light.ip !== null && key === light.ip)
      if (key !== light.id && sameBulb && other !== light) map.delete(key)
    }
    map.set(light.id, light)
    lights.value = sortedMap(map)
  }

  function messageFor(e: unknown): string {
    return e instanceof Error ? e.message : String(e)
  }

  function sameLight(a: LightInfo, b: LightInfo): boolean {
    const keys = Object.keys(b) as (keyof LightInfo)[]
    return keys.length === Object.keys(a).length && keys.every((key) => a[key] === b[key])
  }

  // Keeps the existing object for any light that did not change, so its card
  // does not re-render. A re-render resets a slider's value mid-drag.
  function replaceAll(list: LightInfo[]) {
    const map = new Map<string, LightInfo>()
    for (const light of list) {
      const previous = lights.value.get(light.id)
      map.set(light.id, previous && sameLight(previous, light) ? previous : light)
    }
    lights.value = sortedMap(map)
  }

  /**
   * Re-reads every light in the background, to pick up changes made from a
   * wall switch or another client. Shows no spinner and no error toast, skips
   * if a refresh is already running, and discards its result if the user
   * changed something while it was in flight.
   */
  async function refresh() {
    if (refreshing || loading.value) return
    refreshing = true
    const startedAt = generation
    try {
      const list = await getLights()
      if (startedAt === generation) replaceAll(list)
    } catch (e) {
      console.debug('Background refresh failed:', messageFor(e))
    } finally {
      refreshing = false
    }
  }

  async function loadLights() {
    loading.value = true
    error.value = null
    if (scenes.value.length === 0) void loadScenes()
    try {
      replaceAll(await getLights())
      generation++
    } catch (e) {
      error.value = messageFor(e)
    } finally {
      loading.value = false
    }
  }

  /** Loads the scene list once. Without it the scene picker stays hidden. */
  async function loadScenes() {
    try {
      scenes.value = await getScenes()
    } catch (e) {
      console.debug('Could not load scenes:', messageFor(e))
    }
  }

  /** Turns every reachable light on or off, all at once. */
  async function setAll(on: boolean) {
    const targets = [...lights.value.values()].filter(
      (light) => light.reachable && light.emitting !== on,
    )
    await Promise.all(targets.map((light) => updateLight(light.id, { on })))
  }

  /**
   * Sends a state change. Commands to one light may overlap while a slider is
   * dragged; only the reply to the newest one is applied, so a slow reply to
   * an older command cannot move the card back. The light counts as pending
   * until its newest command settles.
   */
  async function updateLight(id: string, state: SetLightRequest) {
    generation++
    const seq = (latestSeq.get(id) ?? 0) + 1
    latestSeq.set(id, seq)
    setPending(id, true)
    try {
      const updated = await apiSetLight(id, state)
      if (latestSeq.get(id) === seq) put(id, updated)
    } catch (e) {
      if (latestSeq.get(id) === seq) error.value = messageFor(e)
    } finally {
      generation++
      if (latestSeq.get(id) === seq) setPending(id, false)
    }
  }

  async function addLight(ip: string): Promise<boolean> {
    generation++
    error.value = null
    let added = false
    try {
      put(ip, await apiAddLight(ip))
      added = true
    } catch (e) {
      error.value = messageFor(e)
    } finally {
      generation++
    }
    // Adding can move a name over from a bulb's old address, or take the
    // address from a bulb that has moved. Re-read so those cards update too.
    if (added) void refresh()
    return added
  }

  async function renameLight(id: string, name: string | null): Promise<boolean> {
    generation++
    error.value = null
    try {
      put(id, await apiRenameLight(id, name))
      return true
    } catch (e) {
      error.value = messageFor(e)
      return false
    } finally {
      generation++
    }
  }

  async function removeLight(id: string): Promise<boolean> {
    generation++
    error.value = null
    try {
      await apiRemoveLight(id)
      const map = new Map(lights.value)
      map.delete(id)
      lights.value = map
      return true
    } catch (e) {
      error.value = messageFor(e)
      return false
    } finally {
      generation++
    }
  }

  async function discover() {
    loading.value = true
    error.value = null
    notice.value = null
    try {
      const found = await discoverLights()
      await loadLights()
      notice.value =
        found.length === 0
          ? 'No bulbs answered. Check they are on this network, or add one by IP.'
          : `Found ${found.length} ${found.length === 1 ? 'bulb' : 'bulbs'}`
    } catch (e) {
      error.value = messageFor(e)
    } finally {
      loading.value = false
    }
  }

  return {
    lights,
    loading,
    error,
    notice,
    pending,
    scenes,
    setAll,
    loadLights,
    refresh,
    updateLight,
    addLight,
    renameLight,
    removeLight,
    discover,
  }
})
