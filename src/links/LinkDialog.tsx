import { useState } from 'react'
import { copyOf, useCreations, type Creation } from '../creations/state'
import { call } from '../host'
import { ICONS, titleOf, whatIs } from '../panel/Card'
import { projectOf } from '../projects/state'
import { attempt, useApp } from '../store'
import { text } from '../text'
import { nameOf } from '../threads/state'
import type { Chat, FileInfo } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { Dialog, FindBox } from '../ui/parts'

const t = text.links
export type What = 'creation' | 'chat'

interface Row {
  id: string
  icon: IconName
  name: string
  about: string
  at: number
  projectId: string | null
  link: () => Promise<FileInfo>
}

/** Where it is, for one that is not in this project. */
function useWhere() {
  const projects = useApp((s) => s.projects)
  return (chat: Chat | undefined, here: string | null) => (chat?.projectId && chat.projectId !== here ? projects.find((p) => p.id === chat.projectId)?.name : undefined)
}

function useCreationRows(here: string | null): { rows: Row[]; looking: boolean } {
  const chats = useApp((s) => s.chats)
  const { all, looking } = useCreations('', true)
  const where = useWhere()
  const row = (c: Creation): Row => {
    const chat = chats.find((x) => x.id === c.chatId)
    const about = [whatIs(c.item), where(chat, here), chat && (chat.main && chat.projectId !== here ? undefined : nameOf(chat))].filter(Boolean).join(', ')
    return { id: c.item.id, icon: ICONS[c.item.kind], name: titleOf(c.item), about, at: c.at, projectId: chat?.projectId ?? null, link: () => call<FileInfo>('link_creation', copyOf(c)) }
  }
  return { rows: all.map(row), looking }
}

function useChatRows(here: string | null, chatId?: string): { rows: Row[]; looking: boolean } {
  const chats = useApp((s) => s.chats)
  const where = useWhere()
  const rows = chats.filter((c) => c.id !== chatId && !c.archived).map((c): Row => {
    // the main chat bears the name of its project
    const about = c.main ? text.threads.main : where(c, here) ?? ''
    return { id: c.id, icon: 'speech', name: c.title, about, at: c.updatedAt, projectId: c.projectId, link: () => call<FileInfo>('link_chat', { id: c.id }) }
  })
  return { rows: rows.sort((a, b) => b.at - a.at), looking: false }
}

function List({ rows, looking, what, projectId, onPick }: { rows: Row[]; looking: boolean; what: What; projectId: string | null; onPick: (r: Row) => void }) {
  const [words, setWords] = useState('')
  const project = useApp((s) => projectOf(s, projectId))
  const wanted = words.toLowerCase().split(' ').filter(Boolean)
  const shown = rows.filter((r) => wanted.every((w) => `${r.name} ${r.about}`.toLowerCase().includes(w)))
  const here = project ? shown.filter((r) => r.projectId === project.id) : []
  const groups: [string, Row[]][] = project ? [[t.here(project.name), here], [t.elsewhere, shown.filter((r) => r.projectId !== project.id)]] : [['', shown]]
  return (
    <>
      <FindBox label={t.find[what]} value={words} onChange={setWords} />
      <div className="pick-list link-list">
        {looking && <p className="muted">{t.looking}</p>}
        {!looking && !shown.length && <p className="muted">{rows.length ? t.nothing : t.none[what]}</p>}
        {groups.filter(([, l]) => l.length).map(([name, l]) => (
          <section key={name} aria-label={name || undefined}>
            {name && <h3>{name}</h3>}
            {l.map((r) => (
              <button key={r.id} type="button" className="item" onClick={() => onPick(r)}>
                <Icon name={r.icon} />
                <span className="name">{r.name}{r.about && <small>{r.about}</small>}</span>
                <small>{text.projects.when(r.at)}</small>
              </button>
            ))}
          </section>
        ))}
      </div>
    </>
  )
}

const Creations = ({ here, ...p }: { here: string | null; onPick: (r: Row) => void }) => <List {...useCreationRows(here)} {...p} what="creation" projectId={here} />
const Chats = ({ here, chatId, ...p }: { here: string | null; chatId?: string; onPick: (r: Row) => void }) => <List {...useChatRows(here, chatId)} {...p} what="chat" projectId={here} />

/** Chooses something from any project, or from none. The model gets it as it is now. */
export function LinkDialog({ what, chatId, projectId, onLink, onClose }: { what: What; chatId?: string; projectId: string | null; onLink: (f: FileInfo) => void; onClose: () => void }) {
  const [busy, setBusy] = useState(false)
  const pick = async (r: Row) => {
    if (busy) return
    setBusy(true)
    const file = await attempt(r.link())
    if (file) onLink(file)
    onClose()
  }
  const [title, about] = t.pick[what]
  return (
    <Dialog title={title} onClose={onClose}>
      <h2>{title}</h2>
      <p className="muted">{about}</p>
      {what === 'creation' ? <Creations here={projectId} onPick={(r) => void pick(r)} /> : <Chats here={projectId} chatId={chatId} onPick={(r) => void pick(r)} />}
    </Dialog>
  )
}
