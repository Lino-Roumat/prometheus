import { useState, type FormEvent } from 'react'
import { asProblem, call, shell } from '../host'
import { attempt, lookForModels, useApp } from '../store'
import { explain, text } from '../text'
import type { Problem, Source } from '../types'
import { Button, Dialog, Pick } from '../ui/parts'

const t = text.connect

/** Sends a form and keeps what went wrong next to it. */
function useSend<T>(work: () => Promise<T>, onDone: (r: T) => void) {
  const [busy, setBusy] = useState(false)
  const [problem, setProblem] = useState<Problem | null>(null)
  const send = async (e: FormEvent) => {
    e.preventDefault()
    setBusy(true)
    setProblem(null)
    try {
      const result = await work()
      await lookForModels()
      onDone(result)
    } catch (e) {
      setProblem(asProblem(e))
      setBusy(false)
    }
  }
  const said = problem && explain(problem)
  const wrong = said && <div className="problem" role="alert"><p>{said.text}</p>{said.detail && <small>{said.detail}</small>}</div>
  return { busy, send, wrong }
}

const Field = ({ label, hint, ...p }: { label: string; hint?: string } & React.InputHTMLAttributes<HTMLInputElement>) => (
  <label className="field"><b>{label}</b><input spellCheck={false} autoComplete="off" {...p} />{hint && <small className="muted">{hint}</small>}</label>
)

export function Connect({ old, onDone, onClose }: { old: Source | null; onDone: (id: string) => void; onClose: () => void }) {
  const presets = useApp((s) => s.presets)
  const [kind, setKind] = useState(old?.kind ?? presets[0]!.kind)
  const [name, setName] = useState(old?.name ?? '')
  const [url, setUrl] = useState('')
  const [key, setKey] = useState('')
  const preset = presets.find((p) => p.kind === kind)
  const options: [string, string][] = [...presets.map((p): [string, string] => [p.kind, p.name]), ['other', t.another]]
  const { busy, send, wrong } = useSend(
    () => call<{ id: string }>('connect', { id: old?.id, kind, name: preset?.name ?? name, url: preset?.url ?? url, key }),
    (r) => onDone(r.id),
  )
  return (
    <Dialog title={t.title} onClose={onClose}>
      <form onSubmit={(e) => void send(e)}>
        <h2>{old ? t.appTitle(old.name) : t.title}</h2>
        {!old && <Pick label={t.title} value={kind} options={options} onPick={setKind} />}
        {!preset && !old && (
          <>
            <Field label={t.name} required value={name} onChange={(e) => setName(e.target.value)} />
            <Field label={t.url} hint={t.urlHint} required placeholder="https://" value={url} onChange={(e) => setUrl(e.target.value)} />
          </>
        )}
        <Field label={t.key} hint={t.keyHint} type="password" required={!!preset} value={key} onChange={(e) => setKey(e.target.value)} />
        {preset && <button type="button" className="link" onClick={() => void attempt(shell('open_link', { url: preset.keys }))}>{t.getKey(preset.name)}</button>}
        <p className="muted">{t.warning}</p>
        {wrong}
        <div className="actions">
          <Button onClick={onClose}>{text.cancel}</Button>
          <Button kind="main" type="submit" disabled={busy}>{busy ? t.connecting : t.connect}</Button>
        </div>
      </form>
    </Dialog>
  )
}

/** For an app on this PC that was set up to want a key. */
export function Unlock({ source, onClose }: { source: Source; onClose: () => void }) {
  const [key, setKey] = useState('')
  const { busy, send, wrong } = useSend(() => call('unlock_app', { id: source.id, key }), onClose)
  return (
    <Dialog title={t.appTitle(source.name)} onClose={onClose}>
      <form onSubmit={(e) => void send(e)}>
        <h2>{t.appTitle(source.name)}</h2>
        <p className="muted">{t.appAbout(source.name)}</p>
        <Field label={t.key} hint={t.keyHint} type="password" required value={key} onChange={(e) => setKey(e.target.value)} />
        {wrong}
        <div className="actions">
          <Button onClick={onClose}>{text.cancel}</Button>
          <Button kind="main" type="submit" disabled={busy}>{busy ? t.connecting : t.connect}</Button>
        </div>
      </form>
    </Dialog>
  )
}
