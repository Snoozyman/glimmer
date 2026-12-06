import { defineStore } from 'pinia'
import { computed, ref, watch } from 'vue'
import { fetchLatestRelease, isNewer, type Release } from '../lib/updates'

/** The version this build was made from (`src-tauri/tauri.conf.json`). */
export const CURRENT_VERSION = __APP_VERSION__

const STORAGE_KEY = 'glimmer.updates'
const CHECK_EVERY_MS = 24 * 60 * 60 * 1000

interface Saved {
  enabled: boolean
  checkedAt: number
  latest: Release | null
  dismissed: string | null
}

const DEFAULTS: Saved = { enabled: false, checkedAt: 0, latest: null, dismissed: null }

// Kept per browser or app install. Storage can be missing or blocked (private
// windows, cleared site data); the check then just starts switched off.
function load(): Saved {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (raw) return { ...DEFAULTS, ...(JSON.parse(raw) as Partial<Saved>) }
  } catch {
    // Fall through to the defaults.
  }
  return { ...DEFAULTS }
}

function save(saved: Saved) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(saved))
  } catch {
    // Not saved; the setting lasts until the page closes.
  }
}

/**
 * The opt-in check for a newer release. Off until the user switches it on;
 * then it asks GitHub at most once a day.
 */
export const useUpdatesStore = defineStore('updates', () => {
  const saved = load()
  const enabled = ref(saved.enabled)
  const checkedAt = ref(saved.checkedAt)
  const latest = ref<Release | null>(saved.latest)
  const dismissed = ref<string | null>(saved.dismissed)
  const checking = ref(false)
  /** The last check could not reach GitHub. */
  const failed = ref(false)

  watch([enabled, checkedAt, latest, dismissed], () =>
    save({
      enabled: enabled.value,
      checkedAt: checkedAt.value,
      latest: latest.value,
      dismissed: dismissed.value,
    }),
  )

  const newer = computed(() =>
    enabled.value && latest.value && isNewer(latest.value.version, CURRENT_VERSION)
      ? latest.value
      : null,
  )
  /** A newer release the user has not dismissed. */
  const available = computed(() =>
    newer.value && newer.value.version !== dismissed.value ? newer.value : null,
  )
  const upToDate = computed(() => enabled.value && checkedAt.value > 0 && !newer.value)

  /** Asks GitHub, unless switched off or already asked within a day. */
  async function check(force = false) {
    if (!enabled.value || checking.value) return
    if (!force && Date.now() - checkedAt.value < CHECK_EVERY_MS) return
    checking.value = true
    try {
      latest.value = await fetchLatestRelease()
      checkedAt.value = Date.now()
      failed.value = false
    } catch {
      // Offline or rate-limited: try again next time the app opens.
      failed.value = true
    } finally {
      checking.value = false
    }
  }

  function setEnabled(on: boolean) {
    enabled.value = on
    failed.value = false
    if (on) {
      check(true)
    } else {
      latest.value = null
      checkedAt.value = 0
    }
  }

  function dismiss() {
    if (latest.value) dismissed.value = latest.value.version
  }

  return { enabled, checking, failed, available, upToDate, check, setEnabled, dismiss }
})
