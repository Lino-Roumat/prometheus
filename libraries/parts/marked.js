import * as all from 'marked'

// the older way was to call marked itself
window.marked = Object.assign((words, how) => all.marked.parse(words, how), all, { parse: all.marked.parse })
__prometheus.libraries.marked = { ...all, default: all.marked }
