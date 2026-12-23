import { set, useApp } from './store'
import { explain, text } from './text'
import { IconButton } from './ui/parts'

/** What went wrong, at the bottom until it is closed. */
export function Notice() {
  const notice = useApp((s) => s.notice)
  if (!notice) return null
  const { text: words, detail } = explain(notice)
  return (
    <div className="notice" role="alert">
      <div>{words}{detail && <small>{detail}</small>}</div>
      <IconButton icon="close" size={16} label={text.close} onClick={() => set({ notice: null })} />
    </div>
  )
}
