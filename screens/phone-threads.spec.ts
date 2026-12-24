import { answer, ask } from './run'
import { back, expect, menu, say, tellPc, test } from './phones'

test('the work of a project is started and followed on the phone', async ({ page: pc, add }) => {
  const { phone, pc: address } = await add('strata')
  const project = await tellPc<{ id: string }>(address, 'call', 'save_project', { id: null, name: 'Video game' })
  await pc.reload()
  await phone.reload()
  await menu(phone, 'Projects')
  await phone.getByRole('button', { name: 'Video game' }).tap()
  await say(phone, `Use: start_threads ${JSON.stringify({ threads: [{ name: 'Act one', job: 'Write this: The hero leaves home.' }, { name: 'Act two', job: 'slowly' }] })}`)
  const card = answer(phone).getByRole('region', { name: 'Needs your approval' })
  await expect(card).toContainText('Start these 2 threads?')
  expect((await card.boundingBox())!.width).toBeLessThanOrEqual(412)
  for (const what of [card.getByRole('button', { name: 'Start 2 threads' }), card.getByRole('button', { name: 'What Act one should do' })]) expect((await what.boundingBox())!.height).toBeGreaterThanOrEqual(43)
  await card.getByRole('button', { name: 'Start 2 threads' }).tap()

  // the PC shows the same, and hears the result too
  await pc.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: /^Video game/ }).click()
  await expect(pc.getByRole('region', { name: 'Conversations' }).getByRole('listitem')).toHaveCount(3)
  await pc.getByRole('region', { name: 'Conversations' }).getByRole('button', { name: /^Main chat/ }).click()
  for (const screen of [phone, pc]) await expect(screen.getByRole('group', { name: 'Back from the threads' })).toBeVisible({ timeout: 15_000 })
  await expect(phone.locator('.bar-title')).toHaveText('Video gameMain chat')

  // back from the chat is the page of the project, with everything in it
  await back(phone)
  const threads = phone.getByRole('region', { name: 'Conversations' })
  await expect(threads.getByRole('listitem')).toHaveText([/^Main chat/, 'Act oneDone', 'Act twoDone'])
  await threads.getByRole('button', { name: /^Act one/ }).tap()
  await expect(answer(phone)).toContainText('The hero leaves home.')
  await back(phone)
  await expect(threads).toBeVisible()

  // a new main chat, begun on the PC, is there on the phone
  await tellPc(address, 'call', 'end_main', { id: project.id, title: 'Main chat until today' })
  await pc.reload()
  await pc.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Projects', exact: true }).click()
  await pc.getByRole('button', { name: 'Video game' }).last().click()
  await ask(pc, 'a fresh start')
  await expect(answer(pc)).toContainText('a fresh start')
  await expect(threads.getByRole('listitem')).toHaveCount(4)
  await threads.getByRole('button', { name: /^Main chat(?! until)/ }).tap()
  await expect(answer(phone)).toContainText('a fresh start')
})
