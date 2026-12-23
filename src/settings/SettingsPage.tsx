import { useEffect, useState, type ReactNode } from 'react'
import { ModelList } from '../chat/ModelMenu'
import { call, shell } from '../host'
import { attempt, saveSetting, useApp, usualModel } from '../store'
import { text } from '../text'
import type { Effort } from '../types'
import { Icon } from '../ui/Icon'
import { ProgramSettings } from '../agent/Programs'
import { GitHubSettings } from '../github/GitHubSettings'
import { Button, Pick, Popover, Switch } from '../ui/parts'
import { MemorySettings } from '../memory/MemorySettings'
import { WebSettings } from '../web/WebSettings'
import { Sources } from './Sources'

const t = text.settings

export function Row({ name, about, lead, children }: { name: string; about: ReactNode; lead?: ReactNode; children?: ReactNode }) {
  return (
    <div className="setting" role="group" aria-label={name}>
      {lead}
      <div><b>{name}</b><span className="muted">{about}</span></div>
      {children}
    </div>
  )
}

function Section({ name, about, children }: { name: string; about?: string; children: ReactNode }) {
  return (
    <section aria-label={name}>
      <div className="section-title"><h2>{name}</h2>{about && <p className="muted">{about}</p>}</div>
      <div className="rows">{children}</div>
    </section>
  )
}

function NewChats() {
  const settings = useApp((s) => s.settings)
  const model = useApp(usualModel)
  const name = model && (settings.aliases?.[model.key] || model.name)
  const efforts: Effort[] = ['off', 'low', 'medium', 'high']
  return (
    <>
      <Row name={t.model} about={t.modelAbout}>
        <Popover className="model-menu below" button={(p) => <Button {...p}>{name ?? text.box.noModel}<Icon name="down" size={16} /></Button>}>
          {(close) => <ModelList current={model?.key} onPick={(m) => { close(); void saveSetting({ model: m.key }) }} />}
        </Popover>
      </Row>
      <Row name={t.effort} about={t.effortAbout}>
        <Pick label={t.effort} value={settings.effort ?? 'medium'} options={efforts.map((e) => [e, text.efforts[e][0]!])} onPick={(effort) => void saveSetting({ effort })} />
      </Row>
    </>
  )
}

function Data() {
  const [day, setDay] = useState<string | null>(null)
  const [saved, setSaved] = useState<number | null>(null)
  useEffect(() => void attempt(call<string[]>('copies')).then((all) => setDay(all?.at(-1) ?? null)), [])
  const nice = day && new Date(`${day}T12:00`).toLocaleDateString('en', { day: 'numeric', month: 'long' })
  return (
    <>
      <Row name={t.copies} about={t.copiesAbout(nice)}>
        <Button onClick={() => void attempt(shell('open_copies'))}>{t.openFolder}</Button>
      </Row>
      <Row name={t.export} about={saved === null ? t.exportAbout : t.exported(saved)}>
        <Button onClick={() => void attempt(shell<number | null>('export')).then((n) => n !== null && setSaved(n))}>{t.exportDo}</Button>
      </Row>
    </>
  )
}

export function SettingsPage() {
  const { theme = 'windows', size = 'medium', animate = true, expandWork = true } = useApp((s) => s.settings)
  const version = useApp((s) => s.version)
  const options = <T extends string>(names: Record<T, string>) => Object.entries(names) as [T, string][]
  return (
    <div className="settings">
      <h1>{t.title}</h1>
      <Section name={t.look} about={t.lookAbout}>
        <Row name={t.theme} about={t.themeAbout}><Pick label={t.theme} value={theme} options={options(t.themes)} onPick={(theme) => void saveSetting({ theme })} /></Row>
        <Row name={t.size} about={t.sizeAbout}><Pick label={t.size} value={size} options={options(t.sizes)} onPick={(size) => void saveSetting({ size })} /></Row>
        <Row name={t.animate} about={t.animateAbout}><Switch label={t.animate} on={animate} onChange={(animate) => void saveSetting({ animate })} /></Row>
        <Row name="Show work while answering" about="Expand the steps as the model works. Click its status to show or hide them anytime.">
          <Switch label="Show work while answering" on={expandWork} onChange={(expandWork) => void saveSetting({ expandWork })} />
        </Row>
      </Section>
      <Section name={t.models} about={t.modelsAbout}><Sources /><NewChats /></Section>
      <Section name={text.web.title} about={text.web.about}><WebSettings /></Section>
      <Section name={text.memory.title} about={text.memory.about}><MemorySettings /></Section>
      <Section name={text.agent.programs.title} about={text.agent.programs.about}><ProgramSettings /></Section>
      <Section name={text.github.connectors} about={text.github.connectorsAbout}><GitHubSettings /></Section>
      <Section name={t.data} about={t.dataAbout}><Data /></Section>
      <Section name={t.about}><Row name={t.version(version)} about={t.versionAbout} /></Section>
    </div>
  )
}
