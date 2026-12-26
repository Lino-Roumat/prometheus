import { useState } from 'react'
import { text } from '../text'
import type { GitHubStatus } from './types'
import type { Project } from '../types'
import { Icon } from '../ui/Icon'
import { Button, Dialog, FindBox } from '../ui/parts'
import { useRepos, Wrong } from './Connect'
import { downloadRepo, openLink } from './state'

const t = text.github

/** Chooses the repository of a project. Where it goes on this PC is chosen next, in a window of Windows. */
export function PickRepo({ project: p, status, onClose }: { project: Project; status: GitHubStatus; onClose: () => void }) {
  const [asked, setAsked] = useState(false)
  const { repos, problem } = useRepos(asked ? 4000 : undefined)
  const [words, setWords] = useState('')
  const [picked, setPicked] = useState<string | null>(null)
  const wanted = words.toLowerCase().split(' ').filter(Boolean)
  const shown = repos?.filter((r) => wanted.every((w) => `${r.name} ${r.about}`.toLowerCase().includes(w)))
  const go = () => {
    onClose()
    void downloadRepo(p.id, picked!)
  }
  return (
    <Dialog title={t.picker.title} onClose={onClose}>
      <h2>{t.picker.title}</h2>
      <FindBox label={t.picker.find} value={words} onChange={setWords} />
      <div className="pick-list" role="radiogroup" aria-label={t.picker.title}>
        {problem && <Wrong problem={problem} />}
        {!problem && !repos && <p className="muted">{t.allow.looking}</p>}
        {repos && !shown?.length && <p className="muted">{repos.length ? t.picker.none : t.allow.none}</p>}
        {shown?.map((r) => (
          <button key={r.name} type="button" role="radio" aria-checked={picked === r.name} className="item" onClick={() => setPicked(r.name)}>
            <i className="tick">{picked === r.name && <Icon name="check" size={14} />}</i>
            <span className="name">{r.name}{r.about && <small>{r.about}</small>}</span>
            <small>{r.private ? t.picker.private : t.picker.public}</small>
          </button>
        ))}
      </div>
      <button type="button" className="link" onClick={() => { setAsked(true); openLink(status.choose) }}>{t.picker.missing}</button>
      {picked && <p className="muted">{t.picker.where(picked)}{p.folder && ` ${t.picker.instead}`}</p>}
      <div className="actions">
        <Button onClick={onClose}>{text.cancel}</Button>
        <Button kind="main" disabled={!picked} onClick={go}>{t.picker.next}</Button>
      </div>
    </Dialog>
  )
}
