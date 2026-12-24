import { useEffect, useState, type ReactNode } from 'react'
import { ModelList } from '../chat/ModelMenu'
import { call, shell } from '../host'
import { usualModel } from '../chosen'
import { attempt, goTo, saveSetting, useApp } from '../store'
import { text } from '../text'
import { takeTour } from '../tour/state'
import type { Effort } from '../types'
import { Icon } from '../ui/Icon'
import { ProgramSettings } from '../agent/Programs'
import { GitHubSettings } from '../github/GitHubSettings'
import { Button, OnPc, Pick, Popover, Switch } from '../ui/parts'
import { MemorySettings } from '../memory/MemorySettings'
import { WebSettings } from '../web/WebSettings'
import { onPhone } from '../phone/on'
import { ThisPhone } from '../phone/ThisPhone'
import { PhoneSettings } from './Phones'
import { Updates } from './Updates'
import { Sources } from './Sources'

const t = text.settings

export function Row({ name, about, lead, tour, children }: { name: string; about: ReactNode; lead?: ReactNode; tour?: string; children?: ReactNode }) {
  return (
    <div className="setting" role="group" aria-label={name} data-tour={tour}>
      {lead}
      <div><b>{name}</b><span className="muted">{about}</span></div>
      {children}
    </div>
  )
}

/** `part` is what an answer calls it that leads here. */
function Section({ part, name, about, children }: { part: string; name: string; about?: string; children: ReactNode }) {
  return (
    <section id={`settings-${part}`} aria-label={name}>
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
        <Popover title={text.phone.modelTitle} className="model-menu below" button={(p) => <Button {...p}>{name ?? text.box.noModel}<Icon name="down" size={16} /></Button>}>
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
      <Row name={text.archive.title} about={text.archive.about}><Button onClick={() => goTo('archive')}>{text.archive.open}</Button></Row>
      <Row name={t.copies} about={t.copiesAbout(nice)}>
        {onPhone ? <OnPc>{text.phone.settings.copies}</OnPc> : <Button onClick={() => void attempt(shell('open_copies'))}>{t.openFolder}</Button>}
      </Row>
      <Row name={t.export} about={saved === null ? t.exportAbout : t.exported(saved)}>
        <Button onClick={() => void attempt(shell<number | null>('export')).then((n) => n !== null && setSaved(n))}>{t.exportDo}</Button>
      </Row>
    </>
  )
}

/** How it looks. A phone keeps its own, and has its own words for some of it. */
export function Look() {
  const { theme = 'windows', size = 'medium', animate = true, expandWork = true } = useApp((s) => s.settings)
  const own = text.phone.settings
  const options = <T extends string>(names: Record<T, string>) => Object.entries(names) as [T, string][]
  return (
    <>
      <Row name={t.theme} about={onPhone ? own.themeAbout : t.themeAbout}><Pick label={t.theme} value={theme} options={options(onPhone ? own.themes : t.themes)} onPick={(theme) => void saveSetting({ theme })} /></Row>
      <Row name={t.size} about={t.sizeAbout}><Pick label={t.size} value={size} options={options(t.sizes)} onPick={(size) => void saveSetting({ size })} /></Row>
      <Row name={t.animate} about={t.animateAbout}><Switch label={t.animate} on={animate} onChange={(animate) => void saveSetting({ animate })} /></Row>
      <Row name={t.showWork} about={onPhone ? own.showWorkAbout : t.showWorkAbout}>
        <Switch label={t.showWork} on={expandWork} onChange={(expandWork) => void saveSetting({ expandWork })} />
      </Row>
    </>
  )
}

export function SettingsPage() {
  return (
    <div className="settings">
      <h1>{t.title}</h1>
      {onPhone
        ? <Section part="look" name={text.phone.settings.title} about={text.phone.settings.about}><ThisPhone /><Look /></Section>
        : <Section part="look" name={t.look} about={t.lookAbout}><Look /></Section>}
      <Section part="models" name={t.models} about={t.modelsAbout}><Sources /><NewChats /></Section>
      <Section part="web" name={text.web.title} about={text.web.about}><WebSettings /></Section>
      <Section part="memory" name={text.memory.title} about={text.memory.about}><MemorySettings /></Section>
      <Section part="programs" name={text.agent.programs.title} about={text.agent.programs.about}><ProgramSettings /></Section>
      <Section part="connectors" name={text.github.connectors} about={text.github.connectorsAbout}><GitHubSettings /></Section>
      {!onPhone && <Section part="phones" name={text.phone.onPc.title} about={text.phone.onPc.about}><PhoneSettings /></Section>}
      <Section part="data" name={t.data} about={onPhone ? text.phone.settings.dataAbout : t.dataAbout}><Data /></Section>
      <Section part="about" name={t.about}>{onPhone ? <PcVersion /> : <Updates />}<News /></Section>
    </div>
  )
}

function PcVersion() {
  const version = useApp((s) => s.version)
  return <Row name={t.version(version)} about={text.phone.settings.updates}><OnPc /></Row>
}

const News = () => <Row name={text.tour.title} about={text.tour.about} tour="tour"><Button onClick={() => takeTour()}>{text.tour.take}</Button></Row>
