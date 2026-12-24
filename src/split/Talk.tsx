import { useEffect, useLayoutEffect, useRef } from 'react'
import { ChatPage } from '../chat/ChatPage'
import { Panel } from '../panel/Panel'
import { watchRoom } from '../panel/state'
import { onPhone } from '../phone/on'
import { Picture } from '../projects/Picture'
import { projectOf } from '../projects/state'
import { Busy } from '../sidebar/Busy'
import { Beside, useApp } from '../store'
import { text } from '../text'
import { nameOf } from '../threads/state'
import { IconButton } from '../ui/parts'
import { closeBeside, turnTo } from './state'
import './split.css'

/** The name of a conversation beside others. In a narrow window these are the way from one to the other. */
function Head({ id }: { id: string }) {
  const chat = useApp((s) => s.open?.chat)
  const project = useApp((s) => projectOf(s, chat?.projectId))
  if (!chat) return null
  const name = nameOf(chat)
  return (
    <header>
      {project && <Picture icon={project.icon} colour={project.colour} />}
      <button type="button" title={name} onClick={() => turnTo(id)}><h2>{name}</h2></button>
      <Busy chat={id} />
      <IconButton icon="close" size={16} label={text.split.close(name)} onClick={() => closeBeside(id)} />
    </header>
  )
}

function Pane({ id, alone }: { id: string; alone: boolean }) {
  const inUse = useApp((s) => s.open?.chat.id === id)
  const box = useRef<HTMLElement>(null)
  // whoever turns to a conversation wants to write there
  useEffect(() => {
    if (alone || onPhone || !inUse || box.current!.contains(document.activeElement)) return
    box.current!.querySelector('textarea')?.focus()
  }, [inUse, alone])
  const use = () => turnTo(id)
  return (
    <Beside.Provider value={id}>
      <section ref={box} className="pane" data-in-use={inUse} onPointerDownCapture={use} onFocusCapture={use}>
        {!alone && <Head id={id} />}
        <div className="pane-talk"><ChatPage /></div>
      </section>
    </Beside.Provider>
  )
}

/** The conversation, or two or three of them side by side, and the panel on the right. */
export function Talk() {
  const ids = useApp((s) => (s.split.length ? s.split : s.open ? [s.open] : []).map((o) => o.chat.id).join())
  const box = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => watchRoom(box.current!), [])
  const all = ids.split(',').filter(Boolean)
  return (
    <div className="beside" ref={box}>
      <div className="talk" data-count={all.length}>{all.map((id) => <Pane key={id} id={id} alone={all.length === 1} />)}</div>
      <Panel />
    </div>
  )
}
