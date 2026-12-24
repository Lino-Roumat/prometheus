import { useEffect, useState } from 'react'
import { isAway } from '../archive/listed'
import { call } from '../host'
import { onPhone } from '../phone/on'
import { projectOf } from '../projects/state'
import { attempt, openChat, useApp } from '../store'
import { text } from '../text'
import type { Found } from '../types'
import { Dialog, FindBox, IconButton } from '../ui/parts'

/** The project of a chat that was found and when it was used, where there is room for it, and whether it was put away. */
function Where({ id }: { id: string }) {
  const chat = useApp((s) => s.chats.find((c) => c.id === id))
  const away = useApp((s) => !!chat && isAway(s, chat))
  const project = useApp((s) => projectOf(s, chat?.projectId))
  if (!chat || (!onPhone && !away)) return null
  return <small className="where">{(onPhone ? [project?.name, text.projects.when(chat.updatedAt), away && text.archive.is] : [text.archive.is]).filter(Boolean).join(', ')}</small>
}

export function Search({ onClose }: { onClose: () => void }) {
  const [words, setWords] = useState('')
  const [found, setFound] = useState<Found[] | null>(null)
  useEffect(() => {
    if (!words.trim()) return setFound(null)
    let old = false
    const wait = setTimeout(async () => {
      const f = await attempt(call<Found[]>('search', { text: words }))
      if (!old) setFound(f)
    }, 120)
    return () => {
      old = true
      clearTimeout(wait)
    }
  }, [words])
  const go = (f: Found) => {
    onClose()
    void openChat(f.chatId)
  }
  return (
    <Dialog title={text.search.title} onClose={onClose} className="search" typing>
      <form onSubmit={(e) => { e.preventDefault(); if (found?.[0]) go(found[0]) }}>
        {onPhone && <IconButton icon="back" size={22} label={text.phone.back} onClick={onClose} />}
        <FindBox typing label={text.search.placeholder} value={words} onChange={setWords} />
      </form>
      {found && (
        <div className="results">
          {found.map((f) => (
            <button key={f.chatId} type="button" className="item" onClick={() => go(f)}>
              <span>{f.title}{f.excerpt && <small>{f.excerpt}</small>}<Where id={f.chatId} /></span>
            </button>
          ))}
          {!found.length && <p className="muted">{text.search.none}</p>}
        </div>
      )}
    </Dialog>
  )
}
