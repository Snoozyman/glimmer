import { isTauri } from '@tauri-apps/api/core'

/**
 * Opens a web page outside the app: in the system browser on desktop and
 * Android, where the webview would otherwise navigate away from Glimmer, and
 * in a new tab on the web.
 */
export async function openExternal(url: string) {
  if (isTauri()) {
    const { openUrl } = await import('@tauri-apps/plugin-opener')
    await openUrl(url)
  } else {
    window.open(url, '_blank', 'noopener,noreferrer')
  }
}
