import { useLayoutEffect, useRef, useState } from 'react'
import { call } from '../host'
import { chosenEffort, chosenModel, webOn } from '../chosen'
import { answered, attempt, get, goTo, useApp } from '../store'
import { explain, inSettings, text } from '../text'
import { AskCard } from '../agent/AskCard'
import { Changed } from '../agent/Changed'
import { Asking, isAsking, Quizzes, Said } from '../cards/Cards'
import { ASK } from '../cards/shapes'
import { Sent } from '../github/Sent'
import { Did } from '../inside/Did'
import { Played } from '../play/Apps'
import { MemoryNote, useJustSaved } from '../memory/Step'
import { AnswerBody } from '../panel/Card'
import { readParts } from '../panel/pointed'
import { onPhone } from '../phone/on'
import { Back, Started } from '../threads/Started'
import { branch } from '../threads/state'
import { kindOf } from '../steps/kinds'
import { canTake, isPass, runs } from '../steps/max'
import { told } from '../steps/say'
import { Steps } from '../steps/Steps'
import type { Message, OpenChat, Progress } from '../types'
import { Icon } from '../ui/Icon'
import { Nano, type Mood } from '../ui/Nano'
import { Button, CopyButton, IconButton } from '../ui/parts'
import { Sources, WebNote } from '../web/SourceList'
import { withSources } from '../web/sources'
import { useSources } from '../web/state'
import { usePopup } from '../ui/Popup'
import { UsageCard } from './UsageCard'
import { FileChip } from './FileChip'

const t = text.chat

async function again(messageId: string, words?: string) {
  const model = chosenModel(get())
  if (!model) return
  const open = await attempt(call<OpenChat>('again', { messageId, text: words ?? null, model: model.key, effort: chosenEffort(get()), web: webOn(get()) }))
  if (open) answered(open)
  return open
}

function Versions({ m, busy }: { m: Message; busy: boolean }) {
  if (m.versions.length < 2) return null
  const at = m.versions.indexOf(m.id)
  const go = async (n: number) => {
    const open = await attempt(call<OpenChat>('show_version', { id: m.versions[n] }))
    if (open) answered(open)
  }
  return (
    <div className="versions">
      <IconButton icon="left" size={16} label={t.older} disabled={busy || at === 0} onClick={() => void go(at - 1)} />
      <span>{t.versions(at + 1, m.versions.length)}</span>
      <IconButton icon="right" size={16} label={t.newer} disabled={busy || at === m.versions.length - 1} onClick={() => void go(at + 1)} />
    </div>
  )
}

export function Question({ m, busy }: { m: Message; busy: boolean }) {
  const menu = usePopup()
  // null for the main chat
  const giver = useApp((s) => s.chats.find((c) => c.id === s.open?.chat.parent && !c.main)?.title ?? null)
  const [editing, setEditing] = useState(false)
  const [words, setWords] = useState('')
  const [whole, setWhole] = useState(false)
  const [tall, setTall] = useState(false)
  const body = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (body.current) setTall(body.current.scrollHeight > 330)
  }, [m.body, editing])

  // Prometheus asked by itself, when the threads were done
  if (m.writtenBy === 'results') return <div className="question by-itself" data-message={m.id}><Back brings={m.brings} /></div>
  // it goes on with the answers to its questions, which stand above
  if (m.writtenBy === 'answers') return <div className="question by-itself" data-message={m.id}><small className="muted">{text.cards.ask.goesOn}</small></div>
  const said = readParts(m.body)
  const files = m.files.length + said.parts.length > 0 && (
    <div className="chips">
      {m.files.map((f) => <FileChip key={f.id} file={f} />)}
      {said.parts.map((p, n) => <span key={n} className="chip" title={p.code}><Icon name="point" size={16} /><span>{p.name}</span></span>)}
    </div>
  )
  if (editing) {
    const send = async () => {
      if ((words.trim() || m.files.length) && (await again(m.id, words.trimEnd() + said.rest))) setEditing(false)
    }
    return (
      <div className="question editing" data-message={m.id}>
        {files}
        <textarea
          autoFocus aria-label={t.edit} value={words} rows={Math.min(14, words.split('\n').length + 1)} onChange={(e) => setWords(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Escape') setEditing(false)
            if (onPhone || e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return
            e.preventDefault()
            void send()
          }}
        />
        <div className="actions">
          <Button onClick={() => setEditing(false)}>{text.cancel}</Button>
          <Button kind="main" onClick={() => void send()}>{t.editSend}</Button>
        </div>
      </div>
    )
  }
  return (
    <div className="question" data-message={m.id} onContextMenu={menu.open}>
      {menu.render(<>
        <button className="item" onClick={() => void navigator.clipboard.writeText(window.getSelection()?.toString() || said.words)}>{text.copy}</button>
        <button className="item" disabled={busy} onClick={() => { setWords(said.words); setEditing(true) }}>{t.edit}</button>
      </>)}
      {m.writtenBy === 'job' && <small className="muted written-by">{text.threads.given(giver)}</small>}
      {m.writtenBy === 'asked' && <small className="muted written-by">{text.did.asked}</small>}
      <Back brings={m.brings} />
      {files}
      {said.words && (
        <div className="bubble">
          <div ref={body} className={tall && !whole ? 'words cut' : 'words'}>{said.words}</div>
          {tall && <button type="button" className="quiet" onClick={() => setWhole(!whole)}>{whole ? t.less : t.more}</button>}
        </div>
      )}
      <div className="under">
        <Versions m={m} busy={busy} />
        <span className="question-actions">
          <CopyButton value={said.words} label={t.copyQuestion} />
          <IconButton icon="pen" label={t.edit} disabled={busy} onClick={() => { setWords(said.words); setEditing(true) }} />
        </span>
      </div>
    </div>
  )
}

function useStatus(m: Message, running: Progress | null, asks: boolean): { mood: Mood; words: string } {
  const saved = useJustSaved(m.id)
  const behind = useApp((s) => s.chats.find((c) => c.id === running?.behind)?.title)
  if (asks) return { mood: 'ask', words: text.cards.ask.label }
  if (running) {
    if (m.steps.some((s) => s.state === 'asking')) return { mood: 'ask', words: text.agent.ask.label }
    const step = runs(m)
    const phase = running.phase ?? 'reading'
    // after a slow tool it may have to wait for its turn again
    if (step && phase !== 'waiting') return { mood: kindOf(step).mood, words: kindOf(step).now(step) }
    const last = m.steps.at(-1)
    if (phase === 'reading') {
      if (m.body.length > (last?.bodyAt ?? 0)) return { mood: 'speak', words: t.answering }
      if (m.thinking.length > (last?.thinkingAt ?? 0)) return { mood: 'think', words: t.thinking }
    }
    if (phase === 'waiting') return { mood: 'idle', words: behind ? t.behind(behind) : t.phases.waiting }
    return { mood: phase === 'reading' ? 'think' : 'run', words: t.phases[phase] }
  }
  if (saved && m.memory) return { mood: 'save', words: text.memory.now(m.memory) }
  if (m.state === 'failed') return { mood: 'error', words: t.failed }
  if (m.state === 'stopped') return { mood: 'idle', words: t.stopped }
  if (m.state === 'interrupted') return { mood: 'idle', words: t.interrupted }
  return { mood: 'idle', words: t.worked(m.totalMs ?? 0) }
}

export function Answer({ m, running, last, busy }: { m: Message; running: Progress | null; last: boolean; busy: boolean }) {
  const menu = usePopup()
  const expand = useApp(s => s.settings.expandWork ?? true)
  const [choice, setOpen] = useState<boolean>()
  const open = choice ?? (!!running && expand)
  const alias = useApp(s => m.model && s.settings.aliases?.[m.model])
  const place = { m, last, busy }
  const status = useStatus(m, running, isAsking(place))
  const live = !!running
  const steps = !!m.thinking.trim() || m.steps.length > 0
  const answer = told(m).answer
  const sources = useSources(m)
  const problem = m.problem && explain(m.problem)
  return (
    <article className="answer" aria-label={alias || m.modelName || undefined}
      onContextMenu={e => {
        if (!(e.target as Element).closest('dialog')) menu.open(e)
      }}>
      {menu.render(<>
        <button className="item" onClick={() => void navigator.clipboard.writeText(window.getSelection()?.toString() || withSources(answer, sources))} disabled={!answer && menu.shown && !window.getSelection()?.toString()}>{text.copy}</button>
        {steps && <button className="item" onClick={() => setOpen(!open)}>{open ? t.hideSteps : t.showSteps}</button>}
        {!live && <button className="item" disabled={busy} onClick={() => void again(m.id)}>{t.again}</button>}
        {!live && <button className="item" onClick={() => void branch(m.id)}>{text.threads.branchHere}</button>}
      </>)}
      <div className="status" role="status">
        <Nano mood={status.mood} size={52} place={m.place ?? 'local'} />
        {steps
          ? <button type="button" className="step-line" data-live={live} aria-expanded={open} onClick={() => setOpen(!open)}>{status.words}<Icon name={open ? 'down' : 'right'} size={16} /></button>
          : <span data-live={live}>{status.words}</span>}
      </div>
      {steps && open && <Steps m={m} live={live} thinking={live && (status.words === t.thinking || isPass(runs(m)))} />}
      {live && canTake(m) && <p className="note">{text.max.hint}</p>}
      {live && m.steps.filter((s) => s.state === 'asking' && s.tool !== ASK).map((s) => <AskCard key={s.id} step={s} m={m} />)}
      {m.memory && <MemoryNote m={m} step={m.memory} />}
      {m.leftOut > 0 && <p className="note">{t.leftOut(m.leftOut)}</p>}
      {m.filesLeft && <p className="note">{text.projects.left(m.filesLeft)}</p>}
      {m.factsLeft > 0 && <p className="note">{text.memory.left(m.factsLeft)}</p>}
      <WebNote m={m} />
      <Said {...place} />
      {answer.trim() && <AnswerBody m={m} />}
      <Asking {...place} closed={!open} />
      <Quizzes {...place} />
      {!live && answer.trim() && sources.length > 0 && <Sources list={sources} />}
      {problem && (
        <div className="problem" role="alert">
          <p>{problem.text}</p>
          {problem.detail && <small>{problem.detail}</small>}
          <div className="actions">
            {inSettings(m.problem!) && <Button onClick={() => goTo('settings')}>{text.models.openSettings}</Button>}
            {m.state === 'failed' && last && <Button disabled={busy} onClick={() => void again(m.id)}>{t.again}</Button>}
          </div>
        </div>
      )}
      <Started m={m} />
      {!live && <Played m={m} />}
      {!live && <Did m={m} />}
      {!live && <Sent m={m} />}
      {!live && m.changes && <Changed m={m} changes={m.changes} busy={busy} />}
      {!live && (
        <div className="under">
          {answer.trim() && <CopyButton value={withSources(answer, sources)} label={t.copyAnswer} />}
          <IconButton icon="redo" label={t.again} disabled={busy} onClick={() => void again(m.id)} />
          <IconButton icon="branch" label={text.threads.branchHere} onClick={() => void branch(m.id)} />
          <Versions m={m} busy={busy} />
          <UsageCard m={m} />
          <small className="muted">{alias || m.modelName}</small>
        </div>
      )}
    </article>
  )
}
