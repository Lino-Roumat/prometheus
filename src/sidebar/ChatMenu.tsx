import { useState, type ReactNode } from 'react'
import { call } from '../host'
import { onPhone } from '../phone/on'
import { MoveDialog } from '../projects/Dialogs'
import { projectOf } from '../projects/state'
import { canOpenBeside, openBeside } from '../split/state'
import { attempt, get, goTo, leave, openProject, putChat, refreshChats, set, useApp } from '../store'
import { text } from '../text'
import { endMain, nameOf } from '../threads/state'
import type { Chat } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { usePopup } from '../ui/Popup'
import { Ask, Button, Dialog } from '../ui/parts'

const t = text.side

export async function changeChat(id: string, change: { title?: string; pinned?: boolean; projectId?: string }) {
  const chat = await attempt(call<Chat>('change_chat', { id, ...change }))
  if (chat) putChat(chat)
}

async function remove({ id, projectId }: Chat) {
  leave((o) => o.chat.id === id)
  if (get().view === 'chat' && !get().open) projectId ? openProject(projectId) : goTo('home')
  await attempt(call('delete_chat', { id }))
  set({ busy: get().busy.filter((b) => b !== id) })
  await refreshChats()
}

/** On a phone there is no room to write in the row itself. */
function RenameDialog({ chat, onClose }: { chat: Chat; onClose: () => void }) {
  return (
    <Dialog title={text.phone.rename} onClose={onClose} typing>
      <form onSubmit={(e) => {
        e.preventDefault()
        const title = String(new FormData(e.currentTarget).get('title')).trim()
        if (title && title !== chat.title) void changeChat(chat.id, { title })
        onClose()
      }}>
        <h2>{text.phone.rename}</h2>
        <label className="field">{t.name}<input name="title" autoFocus maxLength={120} defaultValue={chat.title} onFocus={(e) => e.target.select()} /></label>
        <div className="actions">
          <Button onClick={onClose}>{text.cancel}</Button>
          <Button kind="main" type="submit">{text.save}</Button>
        </div>
      </form>
    </Dialog>
  )
}

/** What can be done with a chat, from its row in a list or from its own page. */
export function useChatMenu(chat: Chat, rename?: () => void) {
  const menu = usePopup()
  const [open, setOpen] = useState<'name' | 'delete' | 'move' | 'main' | null>(null)
  const canMove = useApp((s) => s.projects.length > 0)
  const beside = useApp((s) => canOpenBeside(s, chat))
  // on the page of a project nothing is open yet, so it goes beside the main chat
  const alone = useApp((s) => s.view === 'project')
  const project = useApp((s) => projectOf(s, chat.projectId)?.name)
  const close = () => setOpen(null)
  const item = (name: string, icon: IconName, act: () => void, danger = false) => (
    <button type="button" className={danger ? 'item danger' : 'item'} onClick={act}><Icon name={icon} size={onPhone ? 20 : 16} />{name}</button>
  )
  const content: ReactNode = (
    <>
      {menu.shown && menu.render(<>
        {beside && item(alone ? text.split.openMain : text.split.open, 'beside', () => void openBeside(chat.id))}
        {chat.main ? item(text.threads.fresh, 'speech', () => setOpen('main')) : <>
        {item(t.rename, 'pen', () => (onPhone || !rename ? setOpen('name') : rename()))}
        {item(chat.pinned ? t.unpin : t.pin, 'pin', () => void changeChat(chat.id, { pinned: !chat.pinned }))}
        {canMove && item(text.projects.move, 'projects', () => setOpen('move'))}
        {item(t.remove, onPhone ? 'bin' : 'close', () => setOpen('delete'), true)}
        </>}
      </>, nameOf(chat), [project, text.projects.when(chat.updatedAt)].filter(Boolean).join(', '))}
      {open === 'main' && <Ask title={text.threads.freshAsk} about={text.threads.freshAbout} yes={text.threads.freshYes} onYes={() => void endMain(chat.projectId!)} onClose={close} />}
      {open === 'name' && <RenameDialog chat={chat} onClose={close} />}
      {open === 'move' && <MoveDialog chat={chat} onMove={(projectId) => void changeChat(chat.id, { projectId })} onClose={close} />}
      {open === 'delete' && <Ask title={t.removeAsk} about={t.removeAbout(chat.title)} yes={t.remove} onYes={() => void remove(chat)} onClose={close} />}
    </>
  )
  return { ...menu, content }
}
