export interface Rgb {
  r: number
  g: number
  b: number
}

const clamp = (value: number) => Math.max(0, Math.min(255, Math.round(value)))

/** Approximate on-screen color of white light at `kelvin` (Tanner Helland's fit). */
export function kelvinToRgb(kelvin: number): Rgb {
  const temp = kelvin / 100
  if (temp <= 66) {
    return {
      r: 255,
      g: clamp(99.4708025861 * Math.log(temp) - 161.1195681661),
      b: clamp(temp <= 19 ? 0 : 138.5177312231 * Math.log(temp - 10) - 305.0447927307),
    }
  }
  return {
    r: clamp(329.698727446 * Math.pow(temp - 60, -0.1332047592)),
    g: clamp(288.1221695283 * Math.pow(temp - 60, -0.0755148492)),
    b: 255,
  }
}

export function rgbToHex({ r, g, b }: Rgb): string {
  return `#${[r, g, b].map((channel) => channel.toString(16).padStart(2, '0')).join('')}`
}

export function hexToRgb(hex: string): Rgb {
  return {
    r: parseInt(hex.slice(1, 3), 16),
    g: parseInt(hex.slice(3, 5), 16),
    b: parseInt(hex.slice(5, 7), 16),
  }
}

export function rgbCss({ r, g, b }: Rgb, alpha = 1): string {
  return `rgb(${r} ${g} ${b} / ${alpha})`
}
