// What went wrong, and what to do about it. The codes come from the core.

import type { Problem } from '../types'

type Say = (app: string) => string

const said: Record<string, Say> = {
  // models
  not_running: (app) => `${app} is closed and could not be opened. Open it, then try again.`,
  not_installed: (app) => `${app} was not found on this PC.`,
  did_not_open: (app) => `${app} is taking too long to open. Check its window, then try again.`,
  cannot_start: (app) => `${app} could not be started.`,
  start_by_hand: (app) => `Prometheus can’t start ${app} by itself. Open it, then try again.`,
  switch_by_hand: (app) => `${app} is running another model and can’t switch by itself. Start it with this model, then try again.`,
  stop_by_hand: (app) => `${app} was started with one model. Close its window to stop it.`,
  load_failed: (app) => `${app} could not load this model. It may need more memory than your PC has free.`,
  model_missing: () => 'This model is no longer available. Choose another one.',
  service_gone: () => 'This service is no longer connected. Choose another model.',
  no_vision: (app) => `${app} can’t look at pictures. Choose a model that can, or remove the picture.`,
  no_tools: (app) => `This model of ${app} can’t use tools. Choose another one.`,
  // the coding agent
  project_busy: () => 'Another chat is changing this project right now. Wait until it is done, or stop it.',
  cannot_undo: () => 'This can’t be undone any more. Only the last 20 tasks of each project can.',
  folder_missing: () => 'The project’s folder is gone or was moved. Choose it again on the project’s page.',
  folder_refused: () => 'This folder holds too much, such as a whole disk or all your documents. Choose the folder of one project.',
  no_space: () => 'The disk is too full to keep a copy of the project, so nothing was changed.',
  not_found: () => 'This is no longer there.',
  not_asking: () => 'This question was already answered.',
  fence: () => 'Programs can’t run safely right now, so none was started. Turn “Let models run programs” off and on again in Settings.',
  cannot_run: () => 'The command could not be started.',
  // connections
  unreachable: (app) => `${app} did not answer. Check that it is running and that you are online.`,
  network: () => 'The connection could not be made.',
  connection_lost: (app) => `The connection to ${app} was lost. What it wrote is kept.`,
  timed_out: (app) => `${app} took too long.`,
  not_a_model_server: () => 'Something answered, but it is not a model service.',
  server_error: (app) => `${app} had a problem on its side. Trying again often helps.`,
  refused: (app) => `${app} did not accept the question.`,
  key_refused: (app) => `${app} did not accept the key. Check it in Settings.`,
  no_credit: (app) => `${app} says there is no credit left. Free models may still work.`,
  limit_reached: (app) => `${app} has reached its limit for now. Wait a little, or choose another model.`,
  filtered: (app) => `${app} blocked this answer.`,
  bad_address: () => 'This address is not complete. It should start with https://',
  unsafe_address: () => 'This address is not safe: your key could be read on the way. Use one that starts with https://',
  // answers
  too_long: () => 'This question is too long for the model. Shorten it, or choose a model with more memory.',
  cut_short: () => 'The answer reached the model’s length limit. Ask it to go on.',
  empty_answer: () => 'The model gave no answer. Try again, or choose another model.',
  still_answering: () => 'This chat is still being answered.',
  // searching the web
  web_used_up: () => 'The free searches are used up for now. Settings shows when they start again.',
  web_too_fast: (app) => `${app} refuses more searches for the moment. Try again in a minute.`,
  web_trouble: (app) => `${app} had a problem on its side.`,
  web_enough: () => 'This answer already used all the searches it may.',
  web_no_words: () => 'The model did not say what to search for.',
  page_unreadable: () => 'This page can’t be read.',
  page_not_allowed: () => 'The model may only open pages it found by searching, or addresses you wrote.',
  // files and data
  bad_file: () => 'This file can’t be read.',
  file_too_big: () => 'This file is too big. The limit is 20 MB.',
  pdf_no_text: () => 'This PDF holds pictures of pages, not text, so it can’t be read yet.',
  not_text: () => 'Prometheus can read pictures, PDFs, text and code. This file is something else.',
  files: () => 'A file could not be saved or opened. Check that the disk is not full.',
  key_store: () => 'The key could not be saved in the Windows password store.',
  bad_link: () => 'This link can’t be opened.',
  storage: () => 'Your data could not be saved. Check that the disk is not full.',
  copy_failed: () => 'Today’s copy could not be made. Check that the disk is not full.',
  newer_data: () => 'Your data was saved by a newer Prometheus. Install the latest version to open it.',
  nothing_to_restore: () => 'Your saved data was damaged and there was no copy yet. The damaged file is kept beside the new one.',
}

export function explain(p: Problem): { text: string; detail: string | null } {
  if (p.code === 'restored') return { text: `Your saved data was damaged, so Prometheus went back to the copy of ${p.detail}. The damaged file is kept.`, detail: null }
  const say = said[p.code]
  return { text: say ? say(p.app ?? 'The model app') : 'Something unexpected happened.', detail: p.detail ?? null }
}

/** Problems that are solved in Settings. */
export const inSettings = (p: Problem) => ['key_refused', 'service_gone', 'no_credit', 'fence'].includes(p.code)
