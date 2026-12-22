import { goTo, saveSetting, useApp } from '../store'
import { Row } from '../settings/SettingsPage'
import { text } from '../text'
import { Button, Switch } from '../ui/parts'
import { useMemories } from './state'

const t = text.memory

export function MemorySettings() {
  const { memory = true, memoryCloud = false } = useApp((s) => s.settings)
  const [all] = useMemories()
  return (
    <>
      <Row name={t.on} about={memory ? t.onAbout : t.offAbout}><Switch label={t.on} on={memory} onChange={(memory) => void saveSetting({ memory })} /></Row>
      <Row name={t.cloud} about={memoryCloud ? t.cloudOnAbout : t.cloudAbout}><Switch label={t.cloud} on={memoryCloud} onChange={(memoryCloud) => void saveSetting({ memoryCloud })} /></Row>
      <Row name={t.list} about={all ? t.facts(all.length) : ''}><Button onClick={() => goTo('memory')}>{t.open}</Button></Row>
    </>
  )
}
