import type { Place } from '../types'
import sprites from './nano.json'

export type Mood = keyof typeof sprites

const paint = (colour: string) => (colour === 'body' ? 'var(--nano)' : colour === 'eyes' ? 'var(--nano-eyes)' : colour)

/** The mascot. Orange for a model on this PC, blue for a cloud one. */
export function Nano({ mood, size, place = 'local' }: { mood: Mood; size: number; place?: Place }) {
  const { seconds, frames } = sprites[mood]
  const n = frames.length
  return (
    <svg className={`nano ${place}`} data-mood={mood} aria-hidden width={size} height={size} viewBox="0 0 26 26" shapeRendering="crispEdges">
      {frames.map((frame, i) => (
        // the mood is part of the key, so every animation starts together
        <g key={mood + i} style={{ opacity: i ? 0 : 1, animation: `nano-${n} ${seconds}s step-end ${((i - n) * seconds) / n}s infinite` }}>
          {frame.map((part, k) => <path key={k} fill={paint(part[0]!)} d={part[1]} />)}
        </g>
      ))}
    </svg>
  )
}

const BODY = sprites.idle.frames[0]!

export function Logo() {
  return (
    <svg className="nano local" aria-hidden width="30" height="31.5" viewBox="3 5 20 21" shapeRendering="crispEdges">
      {BODY.map((part, k) => <path key={k} fill={paint(part[0]!)} d={part[1]} />)}
    </svg>
  )
}

/** Nano's face, the small sign for local or cloud beside a model. */
export function Mark({ place, off }: { place: Place; off?: boolean }) {
  return (
    <svg className={`nano ${off ? 'off' : place}`} aria-hidden width="18" height="18" viewBox="0 0 9 9" shapeRendering="crispEdges">
      <path fill="var(--nano)" d="M4 0h1v2h4v6H0V2h4z" />
      <path fill="var(--nano-eyes)" d="M2 4h1v2h-1zM6 4h1v2h-1z" />
    </svg>
  )
}
