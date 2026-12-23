import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { call } from '../host'
import { Attach } from '../phone/Attach'
import { ModelButton } from '../phone/ModelButton'
import { onPhone } from '../phone/on'
import { attempt, chosenEffort, chosenModel, get, notify, refreshChats, show, useApp, webOn } from '../store'
import { text } from '../text'
import { projectOf } from '../projects/state'
import type { FileInfo, OpenChat } from '../types'
import { IconButton } from '../ui/parts'
import { EffortMenu } from './EffortMenu'
import { FileChip } from './FileChip'
import { useDrop } from './drop'
import { addFile } from './files'
import { ModelMenu } from './ModelMenu'
import { Globe } from '../web/Globe'

interface Draft {
  words: string
  files: FileInfo[]
}

/** What was typed in each chat and not sent yet. */
const drafts = new Map<string, Draft>()
const EMPTY: Draft = { words: '', files: [] }

export function Composer({ chatId, projectId, placeholder }: { chatId?: string; projectId?: string; placeholder: string }) {
  const id = chatId ?? projectId ?? 'new'
  const [draft, setDraft] = useState(drafts.get(id) ?? EMPTY)
  const [reading, setReading] = useState(0)
  const [sending, setSending] = useState(false)
  const opening = useApp((s) => s.opening)
  const model = useApp(chosenModel)
  const busy = useApp((s) => !!chatId && s.busy.includes(chatId))
  const folder = useApp((s) => projectOf(s, projectId ?? s.open?.chat.projectId)?.folder)
  const cannotWork = folder && model && !model.tools
  const area = useRef<HTMLTextAreaElement>(null)
  const picker = useRef<HTMLInputElement>(null)

  const change = (next: (d: Draft) => Draft) => setDraft((d) => {
    const n = next(d)
    drafts.set(id, n)
    return n
  })
  // on a phone that would bring up the keyboard before anything was read
  useEffect(() => { if (!onPhone) area.current?.focus() }, [])
  useLayoutEffect(() => {
    const a = area.current!
    a.style.height = 'auto'
    a.style.height = `${a.scrollHeight}px`
  }, [draft.words])

  const attach = (files: Iterable<File>) => {
    if (get().opening) return
    for (const f of files) {
      setReading((n) => n + 1)
      addFile(f)
        .then((info) => change((d) => ({ ...d, files: [...d.files, info] })), notify)
        .finally(() => setReading((n) => n - 1))
    }
  }

  const over = useDrop(attach)

  const question = useApp((s) => s.asking.find((q) => q.chat === chatId))
  /** While a step waits for a yes, what is typed is the answer to it. */
  const instead = async (step: string) => {
    if (sending || !draft.words.trim()) return
    setSending(true)
    const said = await attempt(call('reply', { id: step, yes: false, words: draft.words }).then(() => true))
    if (said) change((d) => ({ ...d, words: '' }))
    setSending(false)
  }

  const ready = !!model && !busy && !sending && !reading && (!!draft.words.trim() || draft.files.length > 0)
  const send = async () => {
    if (get().opening) return
    if (question) return instead(question.step)
    if (!ready) return
    setSending(true)
    try {
      const open = await call<OpenChat>('ask', {
        chatId: chatId ?? null, projectId: projectId ?? null, text: draft.words, files: draft.files.map((f) => f.id), model: model.key, effort: chosenEffort(get()), web: webOn(get()),
      })
      drafts.delete(id)
      setDraft(EMPTY)
      show(open)
      void refreshChats()
    } catch (e) {
      // nothing was sent, so the words stay in the box
      notify(e)
    } finally {
      setSending(false)
    }
  }

  return (
    <div className="composer" data-over={over} inert={opening} aria-busy={opening}>
      {(draft.files.length > 0 || reading > 0) && (
        <div className="chips">
          {draft.files.map((f) => <FileChip key={f.id} file={f} onRemove={() => change((d) => ({ ...d, files: d.files.filter((x) => x.id !== f.id) }))} />)}
          {reading > 0 && <span className="muted">{text.box.reading}</span>}
        </div>
      )}
      {cannotWork && <p className="cannot">{text.agent.folder.noTools(model.name)}</p>}
      <textarea
        ref={area} disabled={opening} rows={1} aria-label={text.box.label} placeholder={over ? text.box.drop : question ? text.agent.ask.instead : placeholder} value={draft.words}
        onChange={(e) => { const words = e.target.value; change((d) => ({ ...d, words })) }}
        onKeyDown={(e) => {
          // while composing accents or Chinese characters, Enter belongs to the keyboard, and on a phone always
          if (onPhone || e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return
          e.preventDefault()
          void send()
        }}
        onPaste={(e) => {
          if (!e.clipboardData.files.length || e.clipboardData.types.includes('text/plain')) return
          e.preventDefault()
          attach(e.clipboardData.files)
        }}
      />
      <div className="box-row">
        {onPhone ? <Attach picker={picker} /> : <IconButton icon="plus" label={text.box.attach} onClick={() => picker.current!.click()} />}
        <input ref={picker} type="file" multiple hidden onChange={(e) => { attach([...e.target.files!]); e.target.value = '' }} />
        <Globe />
        <span className="space" />
        {onPhone ? <ModelButton /> : <><EffortMenu /><ModelMenu /></>}
        {busy && !(question && draft.words.trim())
          ? <IconButton className="send" icon="stop" label={text.box.stop} onClick={() => void call('stop', { id: chatId }).catch(notify)} />
          : <IconButton className="send" icon="up" label={text.box.send} disabled={question ? sending : !ready} onClick={() => void send()} />}
      </div>
    </div>
  )
}
