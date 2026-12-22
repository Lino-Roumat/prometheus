import { useState } from 'react'
import { Row } from '../settings/SettingsPage'
import { text } from '../text'
import { Ask, Button } from '../ui/parts'
import { ConnectGitHub } from './Connect'
import { disconnectGitHub, useGitHub } from './state'

const t = text.github

export function GitHubSettings() {
  const github = useGitHub()
  const [open, setOpen] = useState<'connect' | 'repositories' | 'disconnect' | null>(null)
  const close = () => setOpen(null)
  return (
    <Row name={t.name} about={github?.login ? t.onAbout(github.login) : t.offAbout}>
      {github && !github.login && <Button onClick={() => setOpen('connect')}>{t.connect}</Button>}
      {github?.login && <Button onClick={() => setOpen('repositories')}>{t.repositories}</Button>}
      {github?.login && <Button kind="danger" onClick={() => setOpen('disconnect')}>{t.disconnect}</Button>}
      {open === 'connect' && <ConnectGitHub onClose={close} />}
      {open === 'repositories' && github && <ConnectGitHub status={github} onClose={close} />}
      {open === 'disconnect' && <Ask title={t.disconnectAsk} about={t.disconnectAbout} yes={t.disconnect} onYes={() => void disconnectGitHub()} onClose={close} />}
    </Row>
  )
}
