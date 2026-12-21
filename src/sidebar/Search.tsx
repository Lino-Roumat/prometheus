import { useEffect, useState } from 'react'
import { call } from '../host'
import { attempt, openChat } from '../store'
import { text } from '../text'
import type { Found } from '../types'
import { Dialog, FindBox } from '../ui/parts'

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
    <Dialog title={text.search.title} onClose={onClose} className="search">
      <form onSubmit={(e) => { e.preventDefault(); if (found?.[0]) go(found[0]) }}>
        <FindBox label={text.search.placeholder} value={words} onChange={setWords} />
      </form>
      {found && (
        <div className="results">
          {found.map((f) => (
            <button key={f.chatId} type="button" className="item" onClick={() => go(f)}>
              <span>{f.title}{f.excerpt && <small>{f.excerpt}</small>}</span>
            </button>
          ))}
          {!found.length && <p className="muted">{text.search.none}</p>}
        </div>
      )}
    </Dialog>
  )
}
