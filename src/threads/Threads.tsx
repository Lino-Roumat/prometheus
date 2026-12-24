import { useState } from 'react'
import { openChat, useApp } from '../store'
import { text } from '../text'
import type { Project } from '../types'
import { useChatMenu } from '../sidebar/ChatMenu'
import { Icon } from '../ui/Icon'
import { IconButton } from '../ui/parts'
import { arrange, type Stand, type Thread } from './order'
import { newThread } from './state'
import './threads.css'

const t = text.threads
/** More than this, and the rest of the page would be far away. */
const SHORT = 12

/** How far a thread is, in a word and a light. */
export function StandNote({ stand }: { stand: Stand }) {
  const light = stand === 'asks' || stand === 'working'
  return <small className="stand" data-stand={stand}>{light && <i className="busy" data-asks={stand === 'asks'} />}{t.stands[stand]}</small>
}

function ThreadRow({ thread: { chat, stand, under } }: { thread: Thread }) {
  const menu = useChatMenu(chat)
  return (
    <li data-under={under} onContextMenu={menu.open}>
      <button type="button" title={chat.title} onClick={() => void openChat(chat.id)}>
        {chat.branchOf && <i className="branch-mark" role="img" aria-label={t.branch} title={t.branch}><Icon name="branch" size={16} /></i>}
        <span>{chat.title}</span>
        {stand ? <StandNote stand={stand} /> : <small>{text.projects.when(chat.updatedAt)}</small>}
      </button>
      {menu.content}
    </li>
  )
}

export function useThreads(projectId: string): Thread[] {
  const chats = useApp((s) => s.chats)
  const asking = useApp((s) => s.asking)
  const busy = useApp((s) => s.busy)
  const waiting = useApp((s) => s.waiting)
  return arrange(chats, projectId, { asking, busy, waiting })
}

/** Every chat of a project except its main chat, the ones that need the person first. */
export function Threads({ project }: { project: Project }) {
  const all = useThreads(project.id)
  const [whole, setWhole] = useState(false)
  const shown = whole ? all : all.slice(0, SHORT)
  return (
    <section className="threads" aria-label={t.title}>
      <div className="aside-title"><h2>{t.title}</h2><IconButton icon="plus" label={t.new} onClick={() => newThread(project.id)} /></div>
      {all.length ? <ul>{shown.map((x) => <ThreadRow key={x.chat.id} thread={x} />)}</ul> : <p className="muted">{t.none}</p>}
      {shown.length < all.length && <button type="button" className="quiet" onClick={() => setWhole(true)}>{t.all(all.length)}</button>}
    </section>
  )
}

/** Leads to the threads and the rest of a project where there is no room for them beside the chat. */
export function ProjectLead({ project, open = false, onClick }: { project: Project; open?: boolean; onClick: () => void }) {
  const all = useThreads(project.id)
  const how = (...stands: Stand[]) => all.filter((x) => x.stand && stands.includes(x.stand)).length
  return (
    <button type="button" className="line project-lead" aria-expanded={open} onClick={onClick}>
      <Icon name={open ? 'back' : 'speech'} size={22} />
      <span><b>{open ? t.main : t.lead}</b>{!open && <small>{t.sum(all.length, how('asks'), how('working', 'waiting'))}</small>}</span>
      {!open && <Icon name="right" />}
    </button>
  )
}
