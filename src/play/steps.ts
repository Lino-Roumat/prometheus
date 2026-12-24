import { field, type Kind } from '../steps/field'
import { text } from '../text'
import type { Step } from '../types'

const t = text.play

/** The tool with which a model offers what it made, see core/src/agent/show.rs. */
export const SHOW = 'show_app'

export const nameOf = (s: Step) => field(s, 'name') ?? ''

/** The apps of an answer. One that was offered twice counts as it was offered last. */
export function appsIn(steps: Step[]): Step[] {
  const all = new Map(steps.filter((s) => s.tool === SHOW && s.state === 'done').map((s) => [nameOf(s).toLowerCase(), s]))
  return [...all.values()]
}

export const playKinds: Record<string, Kind> = {
  [SHOW]: { mood: 'run', now: () => t.making, line: (s) => (s.state === 'done' ? t.made(nameOf(s)) : t.notMade), more: (s) => field(s, 'command') },
}
