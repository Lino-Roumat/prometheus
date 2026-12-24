import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { get, goTo } from '../store'
import { text } from '../text'
import { Nano } from '../ui/Nano'
import { Button, Dialog } from '../ui/parts'
import { NANO, place, type Box } from './place'
import { endTour, readNotes, useTour } from './state'
import type { Tour as Of } from './tours'

const t = text.tour
/** How long a page may take to show the part a stop is about, in milliseconds. */
const PATIENCE = 800

/** Where a part is, in a window of this size. */
type Seen = Box & { width: number; height: number }
const alike = (a: Seen, b: Seen) => (Object.keys(a) as (keyof Seen)[]).every((k) => a[k] === b[k])

/** Where a part of the app is on the screen, followed while its page still moves. null when it isn't there. */
function usePart(name: string | undefined): Seen | null | undefined {
  const [seen, setSeen] = useState<Seen | null>()
  useLayoutEffect(() => {
    if (!name) return setSeen(null)
    const since = performance.now()
    let frame = 0
    const look = () => {
      frame = requestAnimationFrame(look)
      const part = document.querySelector(`[data-tour='${name}']`)
      if (!part) return void (performance.now() - since > PATIENCE && setSeen(null))
      let now = part.getBoundingClientRect()
      if (now.top < 0 || now.bottom > innerHeight) {
        part.scrollIntoView({ block: 'center' })
        now = part.getBoundingClientRect()
      }
      const { left, top, right, bottom } = now
      const next = { left, top, right, bottom, width: innerWidth, height: innerHeight }
      setSeen((old) => (old && alike(old, next) ? old : next))
    }
    look()
    return () => cancelAnimationFrame(frame)
  }, [name])
  return seen
}

/** One stop after the other: Nano on a card, beside the part of the app it is about or with a picture. */
function Stops({ tours }: { tours: Of[] }) {
  const all = tours.flatMap(({ version, stops }) => stops.map((s) => ({ ...s, version })))
  const [n, setN] = useState(0)
  const { version, words: [title, about], go, at, picture: Picture } = all[n]!
  const last = n === all.length - 1
  const card = useRef<HTMLDivElement>(null)
  const next = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    if (go && get().view !== go) goTo(go)
  }, [n])
  const part = usePart(at)
  const [spot, setSpot] = useState<{ left: number; top: number }>()
  useLayoutEffect(() => setSpot(part ? place(part, card.current!.getBoundingClientRect(), part) : undefined), [part, n])
  useEffect(() => next.current!.focus(), [n])
  return (
    <Dialog title={t.title} className={part ? 'tour lit' : 'tour'} onClose={endTour}>
      {part && <div className="tour-light" style={{ left: part.left, top: part.top, width: part.right - part.left, height: part.bottom - part.top }} />}
      <div ref={card} className="tour-card" data-at={at} data-placed={part !== undefined} style={spot && { position: 'fixed', ...spot }}>
        <Nano mood={last ? 'done' : 'speak'} size={NANO} />
        {Picture && <div className="tour-picture" aria-hidden inert><Picture /></div>}
        <div className="tour-words" aria-live="polite">
          <p className="muted"><span>{t.from(version)}</span><span>{t.at(n + 1, all.length)}</span></p>
          <h2>{title}</h2>
          <p>{about}</p>
        </div>
        <div className="actions">
          <button type="button" className="quiet" onClick={last ? readNotes : endTour}>{last ? t.notes : t.skip}</button>
          {n > 0 && <Button onClick={() => setN(n - 1)}>{t.back}</Button>}
          <Button ref={next} kind="main" onClick={() => (last ? endTour() : setN(n + 1))}>{last ? t.done : t.next}</Button>
        </div>
      </div>
    </Dialog>
  )
}

export function Tour() {
  const on = useTour()
  return on && <Stops tours={on.tours} />
}
