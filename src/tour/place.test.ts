import { expect, test } from 'vitest'
import { place } from './place'

const card = { width: 400, height: 200 }
const screen = { width: 1200, height: 800 }

test('the card is beside the part it is about, where there is room', () => {
  expect(place({ left: 0, top: 100, right: 270, bottom: 140 }, card, screen)).toEqual({ left: 294, top: 100 })
  // as wide as the page: above it, or below when it is at the top
  expect(place({ left: 300, top: 700, right: 1100, bottom: 760 }, card, screen)).toEqual({ left: 300, top: 476 })
  expect(place({ left: 300, top: 60, right: 1100, bottom: 120 }, card, screen)).toEqual({ left: 300, top: 196 })
})

test('it never leaves the screen, and Nano has room on top of it', () => {
  expect(place({ left: 0, top: 0, right: 270, bottom: 40 }, card, screen).top).toBe(64)
  expect(place({ left: 0, top: 780, right: 270, bottom: 800 }, card, screen).top).toBe(588)
  expect(place({ left: 0, top: 0, right: 1200, bottom: 800 }, card, screen)).toEqual({ left: 12, top: 588 })
})
