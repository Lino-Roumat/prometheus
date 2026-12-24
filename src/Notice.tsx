import { shell } from './host'
import { attempt, set, useApp } from './store'
import { explain, text } from './text'
import { IconButton } from './ui/parts'

const RELEASE = 'https://github.com/Lino-Roumat/prometheus/releases/tag/v'

/** What went wrong, at the bottom until it is closed. Otherwise how the last update went. */
export function Notice() {
  const notice = useApp((s) => s.notice)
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
  const update = useApp((s) => s.update)
  if (!update?.went) return null
  const { version, well } = update.went
  const close = () => {
    set({ update: { ...update, went: null } })
    void attempt(shell('seen_update'))
  }
  const news = () => {
    close()
    void attempt(shell('open_link', { url: RELEASE + version }))
  }
  return (
    <div className="notice" role="status">
      <div>{well ? text.updates.done(version) : text.updates.failed(version)}</div>
      {well && <button type="button" className="quiet" onClick={news}>{text.updates.whatsNew}</button>}
      <IconButton icon="close" size={16} label={text.close} onClick={close} />
    </div>
  )
}
