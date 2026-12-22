import { useEffect, useState } from 'react'
import { call } from '../host'
import { Row } from '../settings/SettingsPage'
import { attempt, saveSetting, useApp } from '../store'
import { text } from '../text'
import type { WebStatus } from '../types'
import { Switch } from '../ui/parts'

const t = text.web

export function WebSettings() {
  const { web = true } = useApp((s) => s.settings)
  const [status, setStatus] = useState<WebStatus | null>(null)
  useEffect(() => void attempt(call<WebStatus>('web')).then(setStatus), [])
  return (
    <>
      <Row name={t.on} about={t.onAbout}><Switch label={t.on} on={web} onChange={(web) => void saveSetting({ web })} /></Row>
      {status && <Row name={t.left} about={t.leftAbout(status.searches, status.daily, status.againAt)} />}
      {status && <Row name={t.service} about={t.serviceAbout(status.service)} />}
    </>
  )
}
