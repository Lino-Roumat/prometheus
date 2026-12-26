import { useEffect, useState } from 'react'
import { asProblem, call } from '../host'
import { put } from '../projects/state'
import { text } from '../text'
import type { NewRepoLook } from './types'
import type { Problem, Project } from '../types'
import { Button, Dialog, Pick } from '../ui/parts'
import { Files, type One } from './ask'
import { Wrong } from './Connect'
import { downloadRepo } from './state'

const t = text.github.make

/** "My weather app!" becomes "my-weather-app". */
const plain = (name: string) => name.normalize('NFKD').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')

/** Makes a repository for a project, with everything that is in its folder. */
export function NewRepo({ project: p, onClose }: { project: Project; onClose: () => void }) {
  const [name, setName] = useState(plain(p.name))
  const [about, setAbout] = useState(p.about)
  const [seen, setSeen] = useState<'private' | 'public'>('private')
  const [look, setLook] = useState<NewRepoLook | null>(null)
  const [problem, setProblem] = useState<Problem | null>(null)
  const [making, setMaking] = useState(false)
  const see = () => call<NewRepoLook>('look_new_repo', { id: p.id }).then(setLook, (e) => setProblem(asProblem(e)))
  useEffect(() => void see(), [p.id])

  const make = async () => {
    if (!look || !name.trim() || making) return
    setMaking(true)
    setProblem(null)
    try {
      const made = await call<{ repo: string; project: Project }>('create_repo', { id: p.id, name, about, private: seen === 'private', mark: look.mark })
      put(made.project)
      onClose()
      // the folder is chosen next, in a window of Windows
      if (!made.project.repo) void downloadRepo(p.id, made.repo)
    } catch (e) {
      setProblem(asProblem(e))
      setMaking(false)
      // the files may be others by now
      void see()
    }
  }
  const files = (look?.files ?? []) as One[]
  return (
    <Dialog title={t.title} onClose={onClose} locked={making}>
      <form onSubmit={(e) => { e.preventDefault(); void make() }}>
        <h2>{t.title}</h2>
        <label className="field">{t.name}<input value={name} autoFocus maxLength={100} onChange={(e) => setName(e.target.value)} /></label>
        <label className="field">{t.about}<input value={about} placeholder={t.aboutHint} maxLength={200} onChange={(e) => setAbout(e.target.value)} /></label>
        <div className="field seen">{t.seen}<Pick label={t.seen} value={seen} options={[['private', t.private], ['public', t.public]]} onPick={setSeen} /><small className="muted">{t.seenWhy(seen === 'private')}</small></div>
        {problem && <Wrong problem={problem} />}
        {!look && !problem && <p className="muted" role="status">{t.looking}</p>}
        {look && <p className="muted">{files.length ? t.goes(files.length) : look.joins ? t.empty : `${t.place}${p.folder ? ` ${t.apart}` : ''}`}</p>}
        {files.length > 0 && <Files files={files} />}
        {!!look?.kept.length && <p className="muted">{t.kept(look.kept)}</p>}
        <div className="actions">
          <Button onClick={onClose} disabled={making}>{text.cancel}</Button>
          <Button kind="main" type="submit" disabled={!look || !name.trim() || making}>{making ? t.creating : t.create}</Button>
        </div>
      </form>
    </Dialog>
  )
}
