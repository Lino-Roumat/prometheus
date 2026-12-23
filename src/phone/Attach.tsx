import type { RefObject } from 'react'
import { text } from '../text'
import { Icon, type IconName } from '../ui/Icon'
import { IconButton, Popover } from '../ui/parts'

const t = text.phone.add

/** The three ways to add something on a phone. The box keeps the picker, which stays when this closes. */
export function Attach({ picker }: { picker: RefObject<HTMLInputElement | null> }) {
  const way = ([name, about]: string[], icon: IconName, accept: string, camera: boolean, close: () => void) => (
    <button type="button" className="item way" onClick={() => {
      const input = picker.current!
      input.accept = accept
      input.toggleAttribute('capture', camera)
      close()
      input.click()
    }}>
      <i><Icon name={icon} size={22} /></i>
      <span>{name}<small>{about}</small></span>
    </button>
  )
  return (
    <Popover title={t.title} button={(p) => <IconButton icon="plus" size={22} label={text.box.attach} {...p} />}>
      {(close) => <>
        {way(t.camera, 'camera', 'image/*', true, close)}
        {way(t.pictures, 'image', 'image/*', false, close)}
        {way(t.file, 'file', '', false, close)}
      </>}
    </Popover>
  )
}
