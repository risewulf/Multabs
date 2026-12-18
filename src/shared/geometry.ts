export type Rect = { x: number; y: number; width: number; height: number }

export const TITLEBAR = 48
export const PANE_BAR = 36
export const GAP = 8
export const SIDEBAR_OPEN = 228
export const SIDEBAR_CLOSED = 64
export const VIEW_RADIUS = 10

export const MIN_RATIO = 0.25
export const clampRatio = (ratio: number) =>
  Number.isFinite(ratio) ? Math.min(1 - MIN_RATIO, Math.max(MIN_RATIO, ratio)) : 0.5

/**
 * Where each pane sits in the window. The main process places the web views with it and the
 * interface draws the pane bars with it, so the two can never disagree.
 */
export function paneRects(
  width: number,
  height: number,
  count: number,
  ratio: number,
  sidebarOpen: boolean,
): Rect[] {
  const x = sidebarOpen ? SIDEBAR_OPEN : SIDEBAR_CLOSED
  const y = TITLEBAR
  const w = Math.max(0, width - x - GAP)
  const h = Math.max(0, height - y - GAP)

  if (count === 2) {
    const left = Math.round((w - GAP) * clampRatio(ratio))
    return [
      { x, y, width: left, height: h },
      { x: x + left + GAP, y, width: w - GAP - left, height: h },
    ]
  }
  if (count === 3) {
    const each = Math.floor((w - GAP * 2) / 3)
    return [0, 1, 2].map((i) => ({
      x: x + i * (each + GAP),
      y,
      width: i === 2 ? w - 2 * (each + GAP) : each,
      height: h,
    }))
  }
  if (count === 4) {
    const left = Math.floor((w - GAP) / 2)
    const top = Math.floor((h - GAP) / 2)
    return [0, 1, 2, 3].map((i) => {
      const right = i % 2 === 1
      const bottom = i > 1
      return {
        x: right ? x + left + GAP : x,
        y: bottom ? y + top + GAP : y,
        width: right ? w - GAP - left : left,
        height: bottom ? h - GAP - top : top,
      }
    })
  }
  return [{ x, y, width: w, height: h }]
}

/** The part of a pane that holds the website, under the pane bar. */
export const viewRect = (pane: Rect): Rect => ({
  x: pane.x,
  y: pane.y + PANE_BAR,
  width: pane.width,
  height: Math.max(0, pane.height - PANE_BAR),
})
