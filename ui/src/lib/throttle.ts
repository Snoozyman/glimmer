export interface Throttled<T> {
  /** Queues `value`, sending it now or once the interval has passed. */
  push: (value: T) => void
  /** Sends any queued value now; returns whether it sent one. */
  flush: () => boolean
  /** Drops any queued value without sending it. */
  cancel: () => void
}

/**
 * Sends at most one value per `ms` while a control is dragged, always ending
 * with the latest value.
 */
export function throttled<T>(send: (value: T) => void, ms = 150): Throttled<T> {
  let last = 0
  let timer: ReturnType<typeof setTimeout> | undefined
  let queued: { value: T } | undefined

  function flush(): boolean {
    clearTimeout(timer)
    timer = undefined
    if (!queued) return false
    const { value } = queued
    queued = undefined
    last = Date.now()
    send(value)
    return true
  }

  function push(value: T) {
    queued = { value }
    const wait = ms - (Date.now() - last)
    if (wait <= 0) flush()
    else if (timer === undefined) timer = setTimeout(flush, wait)
  }

  function cancel() {
    clearTimeout(timer)
    timer = undefined
    queued = undefined
  }

  return { push, flush, cancel }
}
