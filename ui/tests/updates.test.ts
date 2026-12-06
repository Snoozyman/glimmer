import { describe, expect, test } from 'bun:test'
import { fetchLatestRelease, isNewer, parseVersion, RELEASES_PAGE, toRelease } from '../src/lib/updates'

describe('versions', () => {
  test('parse plain and v-prefixed tags only', () => {
    expect(parseVersion('0.2.0')).toEqual([0, 2, 0])
    expect(parseVersion('v10.0.3')).toEqual([10, 0, 3])
    expect(parseVersion('0.2.0-beta.1')).toBeNull()
    expect(parseVersion('latest')).toBeNull()
  })

  test('compare numerically', () => {
    expect(isNewer('0.2.0', '0.1.0')).toBe(true)
    expect(isNewer('v0.10.0', '0.9.9')).toBe(true)
    expect(isNewer('1.0.0', '0.99.99')).toBe(true)
    expect(isNewer('0.1.0', '0.1.0')).toBe(false)
    expect(isNewer('0.0.9', '0.1.0')).toBe(false)
    expect(isNewer('junk', '0.1.0')).toBe(false)
  })
})

describe('releases', () => {
  test('read the tag and keep links on this repo', () => {
    const page = `${RELEASES_PAGE}/tag/v0.2.0`
    expect(toRelease({ tag_name: 'v0.2.0', html_url: page })).toEqual({ version: '0.2.0', url: page })
    expect(toRelease({ tag_name: 'v0.2.0', html_url: 'https://evil.example/x' })).toEqual({
      version: '0.2.0',
      url: RELEASES_PAGE,
    })
    expect(toRelease({ tag_name: 'nightly' })).toBeNull()
    expect(toRelease(null)).toBeNull()
  })

  test('no release yet is not an error', async () => {
    const fake = (async () => new Response('{}', { status: 404 })) as unknown as typeof fetch
    expect(await fetchLatestRelease(fake)).toBeNull()
  })

  test('other failures throw', async () => {
    const fake = (async () => new Response('{}', { status: 403 })) as unknown as typeof fetch
    await expect(fetchLatestRelease(fake)).rejects.toThrow('403')
  })

  test('asks anonymously', async () => {
    let seen: RequestInit | undefined
    const fake = (async (_url: string, init?: RequestInit) => {
      seen = init
      return new Response(JSON.stringify({ tag_name: 'v0.3.0' }))
    }) as unknown as typeof fetch
    expect(await fetchLatestRelease(fake)).toEqual({ version: '0.3.0', url: RELEASES_PAGE })
    expect(seen?.credentials).toBe('omit')
    expect(seen?.referrerPolicy).toBe('no-referrer')
  })
})
