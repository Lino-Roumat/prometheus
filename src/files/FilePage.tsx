import { useBack } from '../phone/back'
import { set } from '../store'
import { text } from '../text'
import type { FileInfo, Project } from '../types'
import { IconButton } from '../ui/parts'
import { FileView } from './FileView'
import '../panel/panel.css'

const close = () => set({ fileId: null })

/** A file of a project in the place of the project's page, where there is no chat beside it. */
export function FilePage({ project, file }: { project: Project; file: FileInfo }) {
  useBack(true, close)
  return (
    <div className="beside">
      <section className="panel wide" aria-label={file.name}>
        <FileView
          key={file.id} file={file} all={project.files} can={false}
          head={(title, buttons) => <header><IconButton icon="back" label={text.creations.backTo(project.name)} onClick={close} /><h2 title={title}>{title}</h2>{buttons}</header>}
        />
      </section>
    </div>
  )
}
