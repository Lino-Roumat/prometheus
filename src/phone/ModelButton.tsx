import { LEVEL } from '../chat/EffortMenu'
import { ModelList } from '../chat/ModelMenu'
import { choose, chosenEffort, chosenModel, nearestEffort, offered } from '../chosen'
import { useApp } from '../store'
import { text } from '../text'
import { Bars, Icon } from '../ui/Icon'
import { Mark } from '../ui/Nano'
import { Pick, Popover } from '../ui/parts'

/** The model and how long it thinks, together, because a phone has no room for two buttons. */
export function ModelButton() {
  const model = useApp(chosenModel)
  const aliases = useApp((s) => s.settings.aliases)
  const looking = useApp((s) => !s.sources)
  const wanted = useApp(chosenEffort)
  const effort = model && nearestEffort(model, wanted)
  return (
    <Popover
      title={text.phone.modelTitle} className="model-sheet"
      button={(p) => (
        <button type="button" className="box-button" aria-label={text.phone.modelAndEffort} {...p}>
          {model
            ? <><Mark place={model.place} /><b>{aliases?.[model.key] || model.name}</b>{effort && <Bars level={LEVEL[effort]} />}</>
            : <span className="muted">{looking ? text.models.looking : text.box.noModel}</span>}
          <Icon name="down" size={16} />
        </button>
      )}
    >
      {(close) => <>
        <ModelList current={model?.key} onPick={(m) => { close(); void choose({ model: m.key }) }} />
        {model && effort && (
          <section className="effort" aria-label={text.box.effort}>
            <div><b>{text.box.effort}</b><small className="muted">{text.efforts[effort][1]}</small></div>
            <Pick label={text.box.effort} value={effort} options={offered(model).map((e) => [e, text.efforts[e][0]!])} onPick={(e) => void choose({ effort: e })} />
          </section>
        )}
      </>}
    </Popover>
  )
}
