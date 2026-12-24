import { useState } from 'react'
import { ToArchive } from '../archive/ArchivePage'
import { titleOf } from '../panel/Card'
import type { Kind } from '../panel/find'
import { goTo } from '../store'
import { text } from '../text'
import { Nano } from '../ui/Nano'
import { Button, FindBox, Pick } from '../ui/parts'
import { Cell } from './Cell'
import { useCreations } from './state'
import './creations.css'

const t = text.creations
type Group = 'all' | Exclude<Kind, 'code'>
const GROUPS: Exclude<Kind, 'code'>[] = ['web', 'diagram', 'document']

export function CreationsPage() {
  const { all, archived, looking, mark } = useCreations()
  const [words, setWords] = useState('')
  const [group, setGroup] = useState<Group>('all')
  const wanted = words.trim().toLowerCase()
  const there = GROUPS.filter((g) => all.some((c) => c.item.kind === g))
  const at = group === 'all' || there.includes(group) ? group : 'all'
  const shown = all.filter((c) => (at === 'all' || c.item.kind === at) && titleOf(c.item).toLowerCase().includes(wanted))
  return (
    <div className="projects creations">
      <header>
        <h1>{t.title}</h1>
        {all.length > 0 && <FindBox label={t.find} value={words} onChange={setWords} />}
        {there.length > 1 && <Pick<Group> label={t.which} value={at} options={[['all', t.all], ...there.map((g): [Group, string] => [g, t.groups[g]])]} onPick={setGroup} />}
      </header>
      <ul>
        {shown.map((c) => <Cell key={c.item.id} c={c} onMark={(change) => mark(c.item.id, change)} />)}
      </ul>
      {!all.length && (
        <div className="creations-empty">
          <Nano mood={looking ? 'run' : 'idle'} size={78} place="local" />
          {looking ? <p className="muted">{t.looking}</p> : <><h2>{t.empty}</h2><p className="muted">{t.emptyAbout}</p><Button kind="main" onClick={() => goTo('home')}>{t.start}</Button></>}
        </div>
      )}
      {all.length > 0 && !shown.length && <p className="muted none">{t.none}</p>}
      {archived.length > 0 && <ToArchive count={archived.length} />}
    </div>
  )
}
