import { useState, type RefObject } from 'react'
import { WAYS } from '../phone/ways'
import { onPhone } from '../phone/on'
import { text } from '../text'
import type { FileInfo } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { IconButton, Popover } from '../ui/parts'
import { LinkDialog, type What } from './LinkDialog'
import './links.css'

const t = text.links

/** The + of the message box: files, and what there is in Prometheus already. The box keeps the picker, which stays
 *  when the menu closes. */
export function Plus({ picker, chatId, projectId, onLink }: { picker: RefObject<HTMLInputElement | null>; chatId?: string; projectId?: string | null; onLink: (f: FileInfo) => void }) {
  const [what, setWhat] = useState<What | null>(null)
  const way = ([name, about]: readonly string[], icon: IconName, act: () => void) => (
    <button key={name} type="button" className="item way" onClick={act}>
      <i><Icon name={icon} size={onPhone ? 22 : 18} /></i>
      <span>{name}<small>{about}</small></span>
    </button>
  )
  const pick = (accept = '', camera = false) => {
    const input = picker.current!
    input.accept = accept
    input.toggleAttribute('capture', camera)
    input.click()
  }
  return (
    <>
      <Popover title={text.phone.add.title} className="plus-menu" button={(p) => <IconButton icon="plus" size={onPhone ? 22 : undefined} label={t.add} data-tour="plus" {...p} />}>
        {(close) => <>
          {onPhone
            ? WAYS.map(({ words, icon, accept, camera }) => way(words, icon, () => { close(); pick(accept, camera) }))
            : way(t.files, 'file', () => { close(); pick() })}
          {way(t.creation, 'creations', () => { close(); setWhat('creation') })}
          {way(t.chat, 'speech', () => { close(); setWhat('chat') })}
        </>}
      </Popover>
      {what && <LinkDialog what={what} chatId={chatId} projectId={projectId ?? null} onLink={onLink} onClose={() => setWhat(null)} />}
    </>
  )
}
