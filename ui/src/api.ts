import { invoke, isTauri } from '@tauri-apps/api/core'
import type { ApiResponse, DiscoveredLight, LightInfo, SceneInfo, SetLightRequest } from './types'

const API_BASE = import.meta.env.BASE_URL

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  let res: Response
  try {
    res = await fetch(url, init)
  } catch {
    throw new Error('Cannot reach the Glimmer server')
  }
  // Errors from the API carry { ok: false, error }. Others, such as a rejected
  // request body, may not be JSON at all; fall back to the status then.
  let body: ApiResponse<T> | null = null
  try {
    body = await res.json()
  } catch {
    body = null
  }
  if (!res.ok || !body?.ok) {
    throw new Error(body?.error ?? `Request failed (HTTP ${res.status})`)
  }
  return body.data as T
}

async function desktop<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (error) {
    throw new Error(typeof error === 'string' ? error : String(error))
  }
}

export function discoverLights(): Promise<DiscoveredLight[]> {
  if (isTauri()) return desktop('discover_lights')
  return request(`${API_BASE}api/discover`, { method: 'POST' })
}

export function getLights(): Promise<LightInfo[]> {
  if (isTauri()) return desktop('list_lights')
  return request(`${API_BASE}api/lights`)
}

export function getLight(id: string): Promise<LightInfo> {
  if (isTauri()) return desktop('get_light', { id })
  return request(`${API_BASE}api/lights/${encodeURIComponent(id)}`)
}

export function setLight(id: string, state: SetLightRequest): Promise<LightInfo> {
  if (isTauri()) return desktop('set_light', { id, request: state })
  return request(`${API_BASE}api/lights/${encodeURIComponent(id)}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(state),
  })
}

export function addLight(ip: string): Promise<LightInfo> {
  if (isTauri()) return desktop('add_light', { ip })
  return request(`${API_BASE}api/lights`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ip }),
  })
}

export function renameLight(id: string, name: string | null): Promise<LightInfo> {
  if (isTauri()) return desktop('rename_light', { id, name })
  return request(`${API_BASE}api/lights/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ name }),
  })
}

export function removeLight(id: string): Promise<void> {
  if (isTauri()) return desktop('remove_light', { id })
  return request(`${API_BASE}api/lights/${encodeURIComponent(id)}`, { method: 'DELETE' })
}

export function getScenes(): Promise<SceneInfo[]> {
  if (isTauri()) return desktop('list_scenes')
  return request(`${API_BASE}api/scenes`)
}
