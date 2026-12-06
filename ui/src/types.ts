export interface DiscoveredLight {
  ip: string
  mac: string
}

export interface LightInfo {
  /** MAC once known, otherwise the IP. Use it to address the light. */
  id: string
  /** Null when another bulb took the last known address. */
  ip: string | null
  mac: string | null
  name: string | null
  emitting: boolean
  reachable: boolean
  brightness: number | null
  r: number | null
  g: number | null
  b: number | null
  kelvin: number | null
  scene: number | null
  color_mode: string
}

export interface SceneInfo {
  id: number
  name: string
}

export interface SetLightRequest {
  on?: boolean
  dimming?: number
  r?: number
  g?: number
  b?: number
  kelvin?: number
  scene?: number
}

export interface ApiResponse<T> {
  ok: boolean
  data?: T
  error?: string
}
