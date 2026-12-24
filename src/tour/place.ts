export interface Box { left: number; top: number; right: number; bottom: number }
interface Size { width: number; height: number }

const GAP = 24
const EDGE = 12
/** Nano stands on the card. */
export const NANO = 52

const within = (n: number, least: number, most: number) => Math.max(least, Math.min(n, most))

/** Where the card goes: beside the part it is about, where there is room for it, and never off the screen. */
export function place(part: Box, card: Size, screen: Size): { left: number; top: number } {
  const left = within(part.left, EDGE, screen.width - card.width - EDGE)
  const lowest = screen.height - card.height - EDGE
  const top = within(part.top, EDGE + NANO, lowest)
  const above = part.top - GAP - card.height
  const below = part.bottom + GAP + NANO
  if (part.right + GAP <= screen.width - card.width - EDGE) return { left: part.right + GAP, top }
  if (above - NANO >= EDGE) return { left, top: above }
  if (below <= lowest) return { left, top: below }
  return { left, top: lowest }
}
