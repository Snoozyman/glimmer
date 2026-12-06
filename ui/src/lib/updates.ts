/**
 * Looking up the newest published Glimmer release on GitHub.
 *
 * This is the app's only request beyond the bulbs, and it is made only when
 * the update check is switched on (see `stores/updates.ts`). It sends nothing
 * about the user or their lights: one anonymous GET, without cookies or a
 * referrer.
 */

export const RELEASES_PAGE = 'https://github.com/Snoozyman/glimmer/releases'
const LATEST_RELEASE_API = 'https://api.github.com/repos/Snoozyman/glimmer/releases/latest'

export interface Release {
  /** Version without the leading "v", such as "0.2.0". */
  version: string
  /** The release's page on GitHub, where its downloads are. */
  url: string
}

/** Parses `1.2.3` or `v1.2.3`; anything else, including pre-releases, is null. */
export function parseVersion(text: string): [number, number, number] | null {
  const match = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(text.trim())
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null
}

/** Whether `candidate` is a later version than `current`. */
export function isNewer(candidate: string, current: string): boolean {
  const a = parseVersion(candidate)
  const b = parseVersion(current)
  if (!a || !b) return false
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i]! > b[i]!
  }
  return false
}

/**
 * Reads a release from GitHub's JSON. Returns null for anything that is not a
 * plain version tag. The link is only ever this repo's releases page, so a
 * strange reply cannot send the user somewhere else.
 */
export function toRelease(body: unknown): Release | null {
  if (typeof body !== 'object' || body === null) return null
  const { tag_name: tag, html_url: page } = body as Record<string, unknown>
  if (typeof tag !== 'string' || !parseVersion(tag)) return null
  const url = typeof page === 'string' && page.startsWith(`${RELEASES_PAGE}/`) ? page : RELEASES_PAGE
  return { version: tag.trim().replace(/^v/, ''), url }
}

/**
 * Fetches the latest release. Null when the repo has no release yet (GitHub
 * answers 404); throws when GitHub cannot be reached or refuses.
 */
export async function fetchLatestRelease(
  fetchImpl: typeof fetch = (input, init) => fetch(input, init),
): Promise<Release | null> {
  const response = await fetchImpl(LATEST_RELEASE_API, {
    headers: { Accept: 'application/vnd.github+json' },
    credentials: 'omit',
    referrerPolicy: 'no-referrer',
  })
  if (response.status === 404) return null
  if (!response.ok) throw new Error(`GitHub answered HTTP ${response.status}`)
  return toRelease(await response.json())
}
