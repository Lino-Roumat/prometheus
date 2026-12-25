import { onPhone } from './phone/on'
import { set, useApp } from './store'
import { explain, text } from './text'
import { takeTour } from './tour/state'
import { IconButton } from './ui/parts'
import { seenUpdate } from './updates/restart'

/** What went wrong, at the bottom until it is closed. Otherwise what was just put away, or how the last update went. */
export function Notice() {
  const notice = useApp((s) => s.notice)
  const putAway = useApp((s) => s.putAway)
  if (!notice && putAway) {
    return (
      <div className="notice" role="status">
        <div>{text.archive.gone(putAway.name)}</div>
        <button type="button" className="quiet" onClick={() => { set({ putAway: null }); putAway.back() }}>{text.archive.undo}</button>
        <IconButton icon="close" size={16} label={text.close} onClick={() => set({ putAway: null })} />
      </div>
    )
  }
  if (!notice) return <Updated />
  const { text: words, detail } = explain(notice)
  return (
    <div className="notice" role="alert">
      <div>{words}{detail && <small>{detail}</small>}</div>
      <IconButton icon="close" size={16} label={text.close} onClick={() => set({ notice: null })} />
    </div>
  )
}

function Updated() {
  const went = useApp((s) => s.update.went)
  if (!went) return null
  return (
    <div className="notice" role="status">
      <div>{went.well ? text.updates.done(went.version) : text.updates.failed(went.version, onPhone ? text.phone.updates.now : text.updates.restart)}</div>
      {went.well && <button type="button" className="quiet" onClick={() => takeTour()}>{text.tour.title}</button>}
      <IconButton icon="close" size={16} label={text.close} onClick={() => void seenUpdate()} />
    </div>
  )
}
