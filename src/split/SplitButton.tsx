import { listed } from '../archive/listed'
import { projectOf } from '../projects/state'
import { recent } from '../sidebar/recent'
import { useApp } from '../store'
import { text } from '../text'
import type { Thread } from '../threads/order'
import { depthOf, Kind, StandNote, useTree } from '../threads/Threads'
import { nameOf } from '../threads/state'
import type { Chat } from '../types'
import { IconButton, Popover } from '../ui/parts'
import { MOST, openBeside } from './state'

const t = text.split
const OTHERS = 6

/** What can be opened beside the conversation in use: first those of its project. */
function Choices({ close }: { close: () => void }) {
  const open = useApp((s) => s.open?.chat)
  const project = useApp((s) => projectOf(s, open?.projectId))
  const chats = useApp((s) => listed(s).chats)
  const tree = useTree(project?.id ?? '')
  const there = useApp((s) => (s.split.length ? s.split : s.open ? [s.open] : []).map((o) => o.chat.id).join()).split(',')
  const others = recent(chats).filter((c) => !there.includes(c.id) && (!project || c.projectId !== project.id)).slice(0, OTHERS)
  const item = (c: Chat, x?: Thread) => (
    <button key={c.id} type="button" className="item" style={x && depthOf(x.depth)} disabled={there.includes(c.id)} onClick={() => { close(); void openBeside(c.id) }}>
      {x && <Kind chat={c} />}<span>{x ? nameOf(c) : c.title}</span>{x?.stand && <StandNote stand={x.stand} />}
    </button>
  )
  return (
    <>
      {tree.length > 1 && <><h3>{t.project}</h3><div className="tree">{tree.map((x) => item(x.chat, x))}</div></>}
      {others.length > 0 && <><h3>{t.others}</h3>{others.map((c) => item(c))}</>}
      {tree.length < 2 && !others.length && <p className="muted">{t.none}</p>}
    </>
  )
}

/** Splits the screen between the conversation in use and another one. */
export function SplitButton() {
  const count = useApp((s) => s.split.length)
  const full = count >= MOST
  return (
    <Popover title={t.title} className="split-menu below" button={(b) => (
      <IconButton className="panel-button" icon="beside" label={full ? t.full : t.button} aria-pressed={count > 0} disabled={full} {...b} />
    )}>
      {(close) => <Choices close={close} />}
    </Popover>
  )
}
