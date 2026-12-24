import { useState } from 'react'
import { onPhone } from '../phone/on'
import { openChat, useApp } from '../store'
import { text } from '../text'
import { nameOf } from '../threads/state'
import { depthOf, Kind } from '../threads/Threads'
import type { Chat } from '../types'
import { IconButton } from '../ui/parts'
import { Busy } from './Busy'
import { changeChat } from './change'
import { useChatMenu } from './ChatMenu'

const t = text.side

/** One chat. In the tree of a project, `depth` is how far below the first line it is. */
export function Row({ chat, depth }: { chat: Chat; depth?: number }) {
  const [naming, setNaming] = useState(false)
  const menu = useChatMenu(chat, () => setNaming(true))
  const name = nameOf(chat)
  const current = useApp((s) => s.open?.chat.id === chat.id)
  if (naming) {
    const done = (title: string) => {
      setNaming(false)
      if (title.trim() && title !== chat.title) void changeChat(chat.id, { title })
    }
    return (
      <input
        className="rename" aria-label={t.name} defaultValue={chat.title} autoFocus maxLength={120}
        onFocus={(e) => e.target.select()} onBlur={(e) => done(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur()
          if (e.key === 'Escape') setNaming(false)
        }}
      />
    )
  }
  return (
    <div className="chat-row" data-current={current} style={depth === undefined ? undefined : depthOf(depth)} onContextMenu={menu.open}>
      <button type="button" className="chat-link" aria-current={current ? 'page' : undefined} onClick={() => void openChat(chat.id)} onDoubleClick={() => !onPhone && !chat.main && setNaming(true)}>
        {depth !== undefined && <Kind chat={chat} />}
        <span title={name}>{name}</span>
        <Busy chat={chat.id} />
      </button>
      {!onPhone && <div className="popover"><IconButton icon="more" size={16} label={t.more(name)} aria-expanded={menu.shown} onClick={menu.open} /></div>}
      {menu.content}
    </div>
  )
}
