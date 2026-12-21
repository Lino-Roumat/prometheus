import { useState } from 'react'
import { call } from '../host'
import { attempt, lookForModels, useApp } from '../store'
import { explain, text } from '../text'
import type { Source } from '../types'
import { Mark } from '../ui/Nano'
import { Button } from '../ui/parts'
import { Connect, Unlock } from './Connect'
import { PickModels } from './PickModels'
import { Row } from './SettingsPage'

const t = text.settings

function about(s: Source): string {
  if (s.added) return t.connected(s.models.length)
  if (s.status === 'closed') return t.closed
  if (s.status === 'locked') return t.locked
  if (s.problem) return explain({ ...s.problem, app: s.name }).text
  const loaded = s.models.filter((m) => m.loaded)
  return loaded.length === 1 ? t.loaded(loaded[0]!.name) : t.running(s.models.length)
}

function LocalApp({ source: s }: { source: Source }) {
  const [busy, setBusy] = useState(false)
  const [unlocking, setUnlocking] = useState(false)
  const act = async (name: string) => {
    setBusy(true)
    await attempt(call(name, { id: s.id }))
    await lookForModels()
    setBusy(false)
  }
  return (
    <Row name={s.name} about={about(s)} lead={<Mark place="local" off={s.status !== 'ready'} />}>
      {s.status === 'closed' && <Button disabled={busy} onClick={() => void act('open_app')}>{busy ? t.starting : t.start}</Button>}
      {s.status === 'locked' && <Button onClick={() => setUnlocking(true)}>{t.enterKey}</Button>}
      {s.status === 'trouble' && <Button onClick={() => void lookForModels()}>{t.lookAgain}</Button>}
      {s.status === 'ready' && s.models.some((m) => m.loaded) && <Button disabled={busy} title={t.stopAbout} onClick={() => void act('free_app')}>{t.stop}</Button>}
      {unlocking && <Unlock source={s} onClose={() => setUnlocking(false)} />}
    </Row>
  )
}

type Open = { connect: Source | null } | { pick: string } | null

/** Every model app and online service, and the way to add one. */
export function Sources() {
  const sources = useApp((s) => s.sources) ?? []
  const [open, setOpen] = useState<Open>(null)
  const local = sources.filter((s) => !s.added)
  const added = sources.filter((s) => s.added)
  const picked = open && 'pick' in open && added.find((s) => s.id === open.pick)
  return (
    <>
      {local.map((s) => <LocalApp key={s.id} source={s} />)}
      {!local.length && (
        <Row name={t.noApps} about={t.noAppsAbout} lead={<Mark place="local" off />}>
          <Button onClick={() => void lookForModels()}>{t.lookAgain}</Button>
        </Row>
      )}
      {added.map((s) => (
        <Row key={s.id} name={s.name} about={about(s)} lead={<Mark place={s.place} />}>
          <Button onClick={() => setOpen({ pick: s.id })}>{t.choose}</Button>
        </Row>
      ))}
      <Row name={t.other} about={t.otherAbout} lead={<Mark place="cloud" off />}>
        <Button onClick={() => setOpen({ connect: null })}>{t.add}</Button>
      </Row>
      {open && 'connect' in open && <Connect old={open.connect} onClose={() => setOpen(null)} onDone={(id) => setOpen({ pick: id })} />}
      {picked && <PickModels source={picked} onKey={() => setOpen({ connect: picked })} onClose={() => setOpen(null)} />}
    </>
  )
}
