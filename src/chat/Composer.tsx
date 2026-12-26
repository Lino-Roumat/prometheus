import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { call } from '../host'
import { ModelButton } from '../phone/ModelButton'
import { onPhone } from '../phone/on'
import { Plus } from '../links/Plus'
import { answerCard, askedBy } from '../cards/state'
import { chosenModel } from '../chosen'
import { attempt, get, notify, useApp } from '../store'
import { text } from '../text'
import type { FileInfo } from '../types'
import { projectOf } from '../projects/state'
import { IconButton } from '../ui/parts'
import { EffortMenu } from './EffortMenu'
import { FileChip } from './FileChip'
import { drafts, EMPTY, type Draft } from './drafts'
import { useDrop } from './drop'
import { addFile } from './files'
import { ModelMenu } from './ModelMenu'
import { send as ask } from './send'
import { Globe } from '../web/Globe'

/** With a project and no chat, `main` begins its main chat, and without it a thread. */
export function Composer({ chatId, projectId, main, placeholder }: { chatId?: string; projectId?: string; main?: boolean; placeholder: string }) {
  const id = chatId ?? (projectId && (main ? projectId : `new:${projectId}`)) ?? 'new'
  const [draft, setDraft] = useState(drafts.get(id) ?? EMPTY)
  const [reading, setReading] = useState(0)
  const [sending, setSending] = useState(false)
  const opening = useApp((s) => s.opening)
  const model = useApp(chosenModel)
  const afterLocal = useApp((s) => !!chatId && s.open?.chat.id === chatId && s.open.messages.at(-1)?.place === 'local')
  const busy = useApp((s) => !!chatId && s.busy.includes(chatId))
  const inProject = useApp((s) => projectId ?? (chatId ? s.chats.find((c) => c.id === chatId)?.projectId : null) ?? null)
  const folder = useApp((s) => projectOf(s, projectId ?? s.open?.chat.projectId)?.folder)
  const sharesOut = useApp((s) => main || !!(chatId && s.open?.chat.main))
  const cannot = model && !model.tools && (folder ? text.agent.folder.noTools : sharesOut ? text.threads.cannot : null)
  const fromHere = draft.files.find((f) => f.link?.local)
  const area = useRef<HTMLTextAreaElement>(null)
  const picker = useRef<HTMLInputElement>(null)

  const change = (next: (d: Draft) => Draft) => setDraft((d) => {
    const n = next(d)
    drafts.set(id, n)
    return n
  })
  // on a phone that would bring up the keyboard before anything was read, and beside others only one is in use
  useEffect(() => { if (!onPhone && (!chatId || (get().open?.chat.id ?? chatId) === chatId)) area.current?.focus() }, [])
  useLayoutEffect(() => {
    const a = area.current!
    a.style.height = 'auto'
    a.style.height = `${a.scrollHeight}px`
  }, [draft.words])

  const put = (info: FileInfo) => change((d) => ({ ...d, files: [...d.files, info] }))
  const attach = (files: Iterable<File>) => {
    if (get().opening) return
    for (const f of files) {
      setReading((n) => n + 1)
      addFile(f, !!folder)
        .then(put, notify)
        .finally(() => setReading((n) => n - 1))
    }
  }

  const over = useDrop(attach)

  const question = useApp((s) => s.asking.find((q) => q.chat === chatId))
  const asks = useApp((s) => askedBy(s, question?.step))
  /** While a step waits for a yes or for an answer, what is typed is that. */
  const instead = async (step: string) => {
    if (sending || !draft.words.trim()) return
    setSending(true)
    const said = asks ? await answerCard(asks, { words: draft.words }) : await attempt(call('reply', { id: step, yes: false, words: draft.words }).then(() => true))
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
      await ask({ chatId, projectId, main, text: draft.words, files: draft.files.map((f) => f.id), model })
      drafts.delete(id)
      setDraft(EMPTY)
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
      {afterLocal && model?.place === 'cloud' && !busy && <p className="cannot" role="status">{text.box.cloudStart}</p>}
      {model?.place === 'cloud' && fromHere && <p className="cannot" role="status">{text.links.local(fromHere.name)}</p>}
      {cannot && <p className="cannot">{cannot(model.name)}</p>}
      <textarea
        ref={area} disabled={opening} rows={1} aria-label={text.box.label} placeholder={over ? text.box.drop : asks ? text.cards.ask.instead : question ? text.agent.ask.instead : placeholder} value={draft.words}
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
        <Plus picker={picker} chatId={chatId} projectId={inProject} onLink={put} />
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
