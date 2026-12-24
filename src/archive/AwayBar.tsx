import { projectOf } from '../projects/state'
import { useApp } from '../store'
import { text } from '../text'
import type { Chat, Project } from '../types'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import { archiveChat, archiveProject } from './state'
import './archive.css'

const t = text.archive

function Bar({ words, back }: { words: string; back: () => void }) {
  return <div className="away-bar" role="note"><Icon name="box" size={16} /><span>{words}</span><Button onClick={back}>{t.back}</Button></div>
}

/** Over a chat that was put away, by itself or with its project. */
export function AwayChat({ chat }: { chat: Chat }) {
  const project = useApp((s) => projectOf(s, chat.projectId))
  if (chat.archived) return <Bar words={t.chat} back={() => void archiveChat(chat, false)} />
  return project?.archived ? <Bar words={t.inProject} back={() => void archiveProject(project, false)} /> : null
}

export const AwayProject = ({ project }: { project: Project }) => (project.archived ? <Bar words={t.project} back={() => void archiveProject(project, false)} /> : null)
