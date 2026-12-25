// Changing something a model made without leaving it: point at the part, say what should change, and the model
// writes only that part again.

import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { chosenModel } from '../chosen'
import { isFile } from '../files/item'
import { call } from '../host'
import { onPhone } from '../phone/on'
import { notify, useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Nano } from '../ui/Nano'
import { Button, IconButton } from '../ui/parts'
import type { Item } from './items'
import { partOf, selected, withParts, type Part, type Pointed } from './pointed'
import { toggle, usePanel } from './state'

const t = text.panel.point

/** Whether the person is pointing, and at what: in a page by clicking, in a document and in code by selecting. */
export function usePointing(item: Item, content: string) {
  const [on, setOn] = useState(false)
  const [parts, setParts] = useState<Part[]>([])
  const frame = useRef<HTMLIFrameElement>(null)
  const box = useRef<HTMLDivElement>(null)
  const runs = item.kind === 'web' || item.kind === 'diagram'

  const say = (what: { pointing: boolean } | { without: number }) => frame.current?.contentWindow?.postMessage({ prometheus: what }, '*')
  const words = () => {
    const s = getSelection()
    const inside = s && !s.isCollapsed && [s.anchorNode, s.focusNode].every((n) => box.current?.contains(n))
    if (!runs && inside && s.toString().trim()) setParts([selected(content, s.toString(), item.kind === 'document')])
  }
  const turn = (to: boolean) => {
    setParts([])
    // before the box for the words takes the selection away
    if (to) words()
    setOn(to)
  }
  // another version has other parts
  useEffect(() => turn(false), [content])
  useEffect(() => {
    say({ pointing: on })
    if (!on || runs) return
    document.addEventListener('selectionchange', words)
    return () => document.removeEventListener('selectionchange', words)
  }, [on])

  return {
    on, turn, parts, frame, box, runs,
    /** The page is there, also after it was started over. */
    ready: () => { if (on) say({ pointing: true }) },
    point: (all: Pointed[] | null) => {
      if (!on) return
      if (all) setParts(all.map((p) => partOf(content, p, item.kind === 'diagram')))
      else turn(false)
    },
    leaveOut: (n: number) => (runs ? say({ without: n }) : setParts(parts.filter((_, k) => k !== n))),
  }
}

/** Where the person says what should change. */
export function ChangeBar({ item, title, pointing: { parts, runs, leaveOut, turn } }: { item: Item; title: string; pointing: ReturnType<typeof usePointing> }) {
  const [words, setWords] = useState('')
  const [sending, setSending] = useState(false)
  const { ask } = usePanel()
  const model = useApp(chosenModel)
  const busy = useApp((s) => !!s.open && s.busy.includes(s.open.chat.id))
  const area = useRef<HTMLTextAreaElement>(null)
  // on a phone the keyboard would cover what there is to point at
  useEffect(() => { if (!onPhone && (runs || !parts.length)) area.current?.focus() }, [parts])
  useLayoutEffect(() => {
    const a = area.current!
    a.style.height = 'auto'
    a.style.height = `${a.scrollHeight}px`
  }, [words])

  const ready = !!model && !busy && !sending && !!words.trim()
  const send = async () => {
    if (!ready) return
    setSending(true)
    // when it could not be sent, the words stay
    if (await ask(withParts(words, parts, title, isFile(item)), model)) turn(false)
    else setSending(false)
  }
  return (
    <div className="composer change-bar">
      {parts.length > 0 && (
        <div className="chips">
          {parts.map((p, n) => (
            <span key={n} className="chip" title={p.code}><Icon name="point" size={16} /><span>{p.name}</span><IconButton icon="close" size={14} label={t.remove(p.name)} onClick={() => leaveOut(n)} /></span>
          ))}
        </div>
      )}
      <div>
        <textarea
          ref={area} rows={1} aria-label={t.label} placeholder={parts.length ? t.there : runs ? t.page : t.words} value={words} onChange={(e) => setWords(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Escape') turn(false)
            if (onPhone || e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return
            e.preventDefault()
            void send()
          }}
        />
        <IconButton className="send" icon="up" label={t.send} disabled={!ready} onClick={() => void send()} />
      </div>
    </div>
  )
}

/** How a change is going, because the chat that says so may be hidden behind what is shown. `changed` when the answer
 *  to what was asked here did change something. */
export function ChangeNote({ title, changing, missed, changed, hidesChat }: { title: string; changing: boolean; missed: boolean; changed: boolean; hidesChat: () => boolean }) {
  const { asked, ask, wide, widen } = usePanel()
  const [sending, setSending] = useState(false)
  const chat = useApp((s) => s.open?.chat.id)
  const running = useApp((s) => s.open?.running?.messageId ?? null)
  const last = useApp((s) => s.open?.messages.at(-1)?.id)
  const model = useApp(chosenModel)
  if (running && (changing || running === asked)) {
    return (
      <div className="panel-note working" role="status">
        <Nano mood="run" size={40} place={model?.place} />
        <span>{changing ? t.now : t.asked}</span>
        <IconButton icon="stop" label={text.box.stop} onClick={() => void call('stop', { id: chat }).catch(notify)} />
      </div>
    )
  }
  if (running) return null
  if (missed) {
    const again = async () => {
      setSending(true)
      if (model) await ask(t.wholeAsk(title), model)
      setSending(false)
    }
    return <div className="panel-note" role="status"><span>{t.missed}</span><Button disabled={!model || sending} onClick={() => void again()}>{t.whole}</Button></div>
  }
  // it asked something back, or something went wrong
  const nothing = asked && asked === last && !changed
  if (!nothing || !hidesChat()) return null
  return <div className="panel-note" role="status"><span>{t.inChat}</span><Button onClick={() => (wide ? widen() : toggle())}>{t.toChat}</Button></div>
}
