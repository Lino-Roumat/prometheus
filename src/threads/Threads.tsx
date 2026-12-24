import { useState, type CSSProperties } from 'react'
import { listed } from '../archive/listed'
import { onPhone } from '../phone/on'
import { useChatMenu } from '../sidebar/ChatMenu'
import { openChat, useApp } from '../store'
import { text } from '../text'
import type { Chat, Project } from '../types'
import { Icon } from '../ui/Icon'
import { Button, IconButton } from '../ui/parts'
import { treeOf, type Stand, type Thread } from './order'
import { nameOf, newThread } from './state'
import './threads.css'

const t = text.threads
/** More than this, and the rest of the page would be far away. */
const SHORT = 12

/** How far a thread is, in a word and a light. */
export function StandNote({ stand }: { stand: Stand }) {
  const light = stand === 'asks' || stand === 'working'
  return <small className="stand" data-stand={stand}>{light && <i className="busy" data-asks={stand === 'asks'} />}{t.stands[stand]}</small>
}

/** How deep a line of a tree is, for the lines drawn before it. */
export const depthOf = (depth: number) => ({ '--depth': depth }) as CSSProperties

/** A branch has its own picture. The main chat and the threads are told apart by where they are. */
export const Kind = ({ chat }: { chat: Chat }) =>
  chat.main ? <Icon name="speech" size={16} /> : chat.branchOf ? <i className="branch-mark" role="img" aria-label={t.branch} title={t.branch}><Icon name="branch" size={16} /></i> : null

function Line({ thread: { chat, stand, depth } }: { thread: Thread }) {
  const menu = useChatMenu(chat)
  const name = nameOf(chat)
  return (
    <li style={depthOf(depth)} onContextMenu={menu.open}>
      <button type="button" title={name} onClick={() => void openChat(chat.id)}>
        <Kind chat={chat} />
        <span>{name}</span>
        {stand ? <StandNote stand={stand} /> : <small>{text.projects.when(chat.updatedAt)}</small>}
      </button>
      {!onPhone && <IconButton icon="more" size={16} label={text.side.more(name)} aria-expanded={menu.shown} onClick={menu.open} />}
      {menu.content}
    </li>
  )
}

export function useTree(projectId: string): Thread[] {
  // a project in the archive still has its conversations
  const chats = useApp((s) => (s.projects.some((p) => p.id === projectId && p.archived) ? s.chats : listed(s).chats)).filter((c) => !c.archived)
  const asking = useApp((s) => s.asking)
  const busy = useApp((s) => s.busy)
  const waiting = useApp((s) => s.waiting)
  return treeOf(projectId, { chats, asking, busy, waiting })
}

/** All conversations of a project, the threads under the chat they come from. */
export function Threads({ project }: { project: Project }) {
  const all = useTree(project.id)
  const [whole, setWhole] = useState(false)
  const shown = whole ? all : all.slice(0, SHORT)
  return (
    <section className="threads" aria-label={t.title}>
      <div className="aside-title"><h2>{t.title}</h2><Button onClick={() => newThread(project.id)}><Icon name="plus" size={16} />{t.new}</Button></div>
      {all.length ? <ul className="tree">{shown.map((x) => <Line key={x.chat.id} thread={x} />)}</ul> : <p className="muted">{t.none}</p>}
      {shown.length < all.length && <button type="button" className="quiet" onClick={() => setWhole(true)}>{t.all(all.length)}</button>}
    </section>
  )
}
