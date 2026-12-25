import { choose, chosenEffort, chosenModel, nearestEffort, offered } from '../chosen'
import { useApp } from '../store'
import { text } from '../text'
import type { Effort } from '../types'
import { Bars, Icon } from '../ui/Icon'
import { Popover } from '../ui/parts'

export const LEVEL: Record<Effort, 0 | 1 | 2 | 3 | 4> = { off: 0, low: 1, medium: 2, on: 3, high: 3, max: 4 }

/** One line for each, with what it means. */
export const Levels = ({ all, chosen, onPick }: { all: Effort[]; chosen: Effort; onPick: (e: Effort) => void }) => all.map((e) => (
  <button key={e} type="button" className="item" aria-pressed={e === chosen} onClick={() => onPick(e)}>
    <b>{text.efforts[e][0]}</b>
    <small>{text.efforts[e][1]}</small>
    {e === chosen ? <Icon name="check" /> : <i />}
  </button>
))

/** Only there when the model has a choice to offer. */
export function EffortMenu() {
  const model = useApp(chosenModel)
  const wanted = useApp(chosenEffort)
  const effort = model && nearestEffort(model, wanted)
  if (!model || !effort) return null
  return (
    <Popover
      className="effort-menu"
      button={(p) => (
        <button type="button" className="box-button" aria-label={text.box.effort} title={text.box.effort} {...p}>
          <Bars level={LEVEL[effort]} />
          <span className="muted bars-word">{text.efforts[effort][0]}</span>
        </button>
      )}
    >
      {(close) => (
        <section aria-label={text.box.effort}>
          <h3>{text.box.effort}</h3>
          <Levels all={offered(model)} chosen={effort} onPick={(e) => { close(); void choose({ effort: e }) }} />
        </section>
      )}
    </Popover>
  )
}
