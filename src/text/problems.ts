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
  // GitHub
  github_not_connected: () => 'GitHub is not connected. Connect it in Settings.',
  github_signed_out: () => 'GitHub ended the connection. Connect it again in Settings.',
  github_app: () => 'GitHub gives Prometheus no code. In the settings of its GitHub App, “Enable Device Flow” must be ticked.',
  github_code_old: () => 'The code is too old. Get a new one.',
  github_denied: () => 'You said no on GitHub, so nothing was connected.',
  github_trouble: () => 'GitHub had a problem on its side. Trying again often helps.',
  github_busy: () => 'GitHub answers no more questions for the moment. Try again in a few minutes.',
  github_not_allowed: () => 'GitHub does not let Prometheus do this. Check in Settings, under Connectors, that you chose this repository.',
  github_missing: () => 'This is not on GitHub, or Prometheus may not see it. Check in Settings, under Connectors, that you chose this repository.',
  github_refused: () => 'GitHub did not accept this.',
  github_no_copy: () => 'The project’s folder is not a copy of this repository any more. Choose the repository again.',
  github_empty: () => 'This repository is empty, so there is nothing to work on yet.',
  github_foreign: () => 'This pull request comes from another person’s copy, so it can be read but not brought to this PC.',
  github_over: () => 'This pull request is no longer open.',
  github_merged: () => 'The pull request the folder was on is merged. What comes next needs the latest main version first.',
  github_closed: () => 'The pull request the folder was on was closed.',
  github_too_many: () => 'Far too many files changed. Most likely something was built or downloaded into the project.',
  github_workflow: () => 'Prometheus may not change how GitHub builds and tests a project. Do that part on GitHub.',
  github_half: () => 'The changes are on GitHub, but the pull request could not be opened. Try again.',
  github_pushed: () => 'GitHub received the branch, but the local checkout could not be updated. Check the branch on GitHub before retrying.',
  github_review_size: () => 'The full text preview exceeds the 2 MB limit. Split the changes into smaller pull requests.',
  github_staging: () => 'A staged edit differs from the working file. Resolve the staging difference in Git first.',
  github_sensitive: () => 'A tracked file that may contain passwords changed. Review it locally and exclude the change before sending.',
  github_sensitive_new: () => 'A file that may contain passwords is being removed together with new files. Send the removal on its own, so that no password can slip through under another name.',
  github_changed: () => 'The project changed while you were deciding, so nothing was sent.',
  folder_taken: () => 'There is already something with this name in that place. Choose another place.',
  folder_locked: () => 'Another program is using git in the project’s folder. Try again in a moment.',
  folder_unfinished: () => 'Git is in the middle of something in the project’s folder, such as a merge. Finish that first.',
  folder_apart: () => 'The folder and GitHub each have changes the other does not, and Prometheus does not mix them by itself.',
  folder_behind: () => 'Something was added to this pull request on GitHub. Get the latest first.',
  folder_clash: () => 'Files you changed are in the way, so nothing was touched. Send or undo those changes first.',
  git_trouble: () => 'Something went wrong with the project’s copy of the repository.',
  // phones
  pc_away: () => 'Your PC did not answer.',
  only_on_pc: () => 'This can only be done on the PC.',
  phone_unknown: () => 'This phone was not added, or it was removed.',
  phone_code: () => 'This code was already used or is too old. Get a new one on your PC.',
  phone_too_many: () => 'There is room for eight phones. Remove one first.',
  phone_unreachable: () => 'Phones can’t get here at the moment. Try again in a few seconds.',
  phone_link: () => 'Prometheus could not open its private line.',
  // files and data
  bad_file: () => 'This file can’t be read.',
  file_too_big: () => 'This file is too big. The limit is 20 MB.',
  pdf_no_text: () => 'This PDF holds pictures of pages, not text, so it can’t be read yet.',
  not_text: () => 'Prometheus can read pictures, PDFs, text, code and zips. This file is something else.',
  zip_no_text: () => 'No file in this zip holds words that can be read. Drop pictures by themselves, not in a zip.',
  zip_locked: () => 'This zip has a password, so it can’t be read. Unpack it first, then add the files.',
  zip_too_full: () => 'There is too much in this zip. Make one with only the folders that matter.',
  files: () => 'A file could not be saved or opened. Check that the disk is not full.',
  key_store: () => 'The key could not be saved in the Windows password store.',
  bad_link: () => 'This link can’t be opened.',
  storage: () => 'Your data could not be saved. Check that the disk is not full.',
  copy_failed: () => 'Today’s copy could not be made. Check that the disk is not full.',
  update_network: () => 'Could not reach GitHub. Check your connection and try again later.',
  update_unverified: () => 'The release changed or could not be verified. Nothing was installed. Check again later.',
  update_busy: () => 'Wait for active chats and other tasks to finish, then try again.',
  update_backup: () => 'The backup could not be verified. Nothing was installed. Check your free disk space.',
  update_launch: () => 'Windows could not start the installer. Your backup is safe.',
  newer_data: () => 'Your data was saved by a newer Prometheus. Install the latest version to open it.',
  nothing_to_restore: () => 'The saved data is damaged, and no daily copy could take its place. Nothing was changed or deleted.',
  not_damaged: () => 'Your data is fine, so nothing was changed.',
}

export function explain(p: Problem): { text: string; detail: string | null } {
  if (p.code === 'restored') return { text: `Prometheus restored your data from the backup dated ${p.detail}. Any damaged original was kept.`, detail: null }
  const say = said[p.code]
  return { text: say ? say(p.app ?? 'The model app') : 'Something unexpected happened.', detail: p.detail ?? null }
}

/** Problems that are solved in Settings. */
export const inSettings = (p: Problem) => ['key_refused', 'service_gone', 'no_credit', 'fence', 'github_not_connected', 'github_signed_out'].includes(p.code)
