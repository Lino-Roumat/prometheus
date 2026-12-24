import { choose, chosenEffort, chosenModel, nearestEffort } from '../chosen'
import { useApp } from '../store'
import { text } from '../text'
import type { Effort } from '../types'
import { Bars, Icon } from '../ui/Icon'
import { Popover } from '../ui/parts'

export const LEVEL: Record<Effort, 0 | 1 | 2 | 3> = { off: 0, low: 1, medium: 2, on: 3, high: 3 }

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
          {model.efforts.map((e) => (
            <button key={e} type="button" className="item" aria-pressed={e === effort} onClick={() => { close(); void choose({ effort: e }) }}>
              <b>{text.efforts[e][0]}</b>
              <small>{text.efforts[e][1]}</small>
              {e === effort ? <Icon name="check" /> : <i />}
            </button>
          ))}
        </section>
      )}
    </Popover>
  )
}
