import { useEffect, useState } from 'react'
import { shell } from '../host'
import { onPhone } from '../phone/on'
import { attempt, set, useApp } from '../store'
import { text } from '../text'
import { Row } from '../settings/SettingsPage'
import { Button, OnPc, Switch } from '../ui/parts'

const t = text.agent.programs

/** Whether models can run programs. Windows is asked, because someone could have removed what it needs. */
function usePrograms() {
  const on = useApp((s) => s.programs)
  const [turning, setTurning] = useState(false)
  useEffect(() => void attempt(shell<boolean>('programs')).then((programs) => set({ programs })), [])
  const turn = async (to: boolean) => {
    setTurning(true)
    const programs = await attempt(shell<boolean>('programs', { turn: to }))
    if (programs !== null) set({ programs })
    setTurning(false)
  }
  return { on, turning, turn }
}

export function ProgramSettings() {
  const { on, turning, turn } = usePrograms()
  return (
    <Row name={t.name} about={turning ? (on ? t.turningOff : t.turningOn) : on ? t.onAbout : t.offAbout}>
      {onPhone ? <OnPc /> : <Switch label={t.name} on={!!on} disabled={turning || on === null} onChange={(to) => void turn(to)} />}
    </Row>
  )
}

/** On the page of a project, as long as it is off. */
export function ProgramOffer() {
  const { on, turning, turn } = usePrograms()
  if (on !== false) return null
  if (onPhone) return <p className="muted">{text.phone.project.programs}</p>
  return (
    <div className="offer">
      <b>{t.name}</b>
      <p className="muted">{turning ? t.turningOn : t.offAbout}</p>
      <Button disabled={turning} onClick={() => void turn(true)}>{t.turnOn}</Button>
    </div>
  )
}
