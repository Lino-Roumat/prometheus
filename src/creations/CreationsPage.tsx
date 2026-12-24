import { useState } from 'react'
import { ICONS, titleOf, whatIs } from '../panel/Card'
import type { Kind } from '../panel/find'
import { openCreation } from '../panel/state'
import { goTo, openChat, useApp } from '../store'
import { text } from '../text'
import { Icon, type IconName } from '../ui/Icon'
import { Nano } from '../ui/Nano'
import { usePopup } from '../ui/Popup'
import { Button, FindBox, IconButton, Pick } from '../ui/parts'
import { useCreations, type Creation } from './state'
import './creations.css'

const t = text.creations
type Group = 'all' | Exclude<Kind, 'code'>
const GROUPS: Exclude<Kind, 'code'>[] = ['web', 'diagram', 'document']

function Cell({ c, onMark }: { c: Creation; onMark: (change: { pinned?: boolean; hidden?: boolean }) => void }) {
  const menu = usePopup()
  const chat = useApp((s) => s.chats.find((x) => x.id === c.chatId)?.title ?? '')
  const name = titleOf(c.item)
  const open = () => void openCreation(c.chatId, c.item.versions.at(-1)!.ref)
  const item = (words: string, icon: IconName, act: () => void) => <button type="button" className="item" onClick={act}><Icon name={icon} size={16} />{words}</button>
  return (
    <li onContextMenu={menu.open}>
      <button type="button" className="creation" aria-label={name} onClick={open}>
        <span className="tile plain"><Icon name={ICONS[c.item.kind]} /></span>
        <b>{name}</b>
        <span className="muted">{chat}</span>
        <small>
          <span>{[whatIs(c.item), t.versions(c.item.versions.length)].filter(Boolean).join(', ')}</span>
          <span>{c.pinned && <Icon name="pin" size={14} />}{text.projects.when(c.at)}</span>
        </small>
      </button>
      <IconButton icon="more" size={18} label={t.more(name)} aria-expanded={menu.shown} onClick={menu.open} />
      {menu.shown && menu.render(<>
        {item(t.open, 'larger', open)}
        {item(t.toChat, 'speech', () => void openChat(c.chatId))}
        {item(c.pinned ? t.unpin : t.pin, 'pin', () => onMark({ pinned: !c.pinned }))}
        {item(t.hide, 'close', () => onMark({ hidden: true }))}
      </>, name)}
    </li>
  )
}

export function CreationsPage() {
  const { all, looking, mark } = useCreations()
  const [words, setWords] = useState('')
  const [group, setGroup] = useState<Group>('all')
  const [gone, setGone] = useState<Creation | null>(null)
  const wanted = words.trim().toLowerCase()
  const there = GROUPS.filter((g) => all.some((c) => c.item.kind === g))
  const at = group === 'all' || there.includes(group) ? group : 'all'
  const shown = all.filter((c) => (at === 'all' || c.item.kind === at) && titleOf(c.item).toLowerCase().includes(wanted))
  return (
    <div className="projects creations">
      <header>
        <h1>{t.title}</h1>
        {all.length > 0 && <FindBox label={t.find} value={words} onChange={setWords} />}
        {there.length > 1 && <Pick<Group> label={t.which} value={at} options={[['all', t.all], ...there.map((g): [Group, string] => [g, t.groups[g]])]} onPick={setGroup} />}
      </header>
      <ul>
        {shown.map((c) => <Cell key={c.item.id} c={c} onMark={(change) => { void mark(c.item.id, change); setGone(change.hidden ? c : null) }} />)}
      </ul>
      {!all.length && !gone && (
        <div className="creations-empty">
          <Nano mood={looking ? 'run' : 'idle'} size={78} place="local" />
          {looking ? <p className="muted">{t.looking}</p> : <><h2>{t.empty}</h2><p className="muted">{t.emptyAbout}</p><Button kind="main" onClick={() => goTo('home')}>{t.start}</Button></>}
        </div>
      )}
      {all.length > 0 && !shown.length && <p className="muted none">{t.none}</p>}
      {gone && (
        <div className="gone" role="status">
          <span>{t.hidden(titleOf(gone.item))}</span>
          <button type="button" onClick={() => { void mark(gone.item.id, { hidden: false }); setGone(null) }}>{t.undo}</button>
        </div>
      )}
    </div>
  )
}
