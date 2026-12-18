import assert from 'node:assert/strict'
import { test } from 'node:test'
import { addTab, closeTab, emptyWorkspace, moveTab, removeAccount, reviveWorkspace, setPaneCount, showTab } from '../src/shared/workspace.ts'
import type { Workspace } from '../src/shared/types.ts'

const account = (id: string) => ({ id, siteId: 'discord', url: 'https://discord.com/app', name: id, color: '#FF5C38' })
const tab = (id: string, accountId = 'a') => ({ id, accountId, url: 'https://discord.com/app', title: '' })
const make = (ids: string[], panes: (string | null)[], focused = 0): Workspace => ({
  ...emptyWorkspace(), accounts: [account('a'), account('b')], tabs: ids.map((id) => tab(id)), panes, focused,
})
const order = (ws: Workspace) => ws.tabs.map((t) => t.id).join('')

test('a tab already on screen is focused, not moved', () => {
  const ws = showTab(make(['1', '2'], ['1', '2']), '2')
  assert.deepEqual(ws.panes, ['1', '2'])
  assert.equal(ws.focused, 1)
})

test('a hidden tab takes the focused pane', () => {
  assert.deepEqual(showTab(make(['1', '2', '3'], ['1', '2'], 1), '3').panes, ['1', '3'])
})

test('a new tab opens right after the current one', () => {
  const ws = addTab(make(['1', '2'], ['1']), tab('3'))
  assert.equal(order(ws), '132')
  assert.deepEqual(ws.panes, ['3'])
  assert.deepEqual(addTab(make(['1', '2'], ['1']), tab('3'), false).panes, ['1'])
})

test('closing a tab gives its pane to the nearest hidden tab', () => {
  assert.deepEqual(closeTab(make(['1', '2', '3', '4'], ['3', '4']), '3').panes, ['2', '4'])
  assert.deepEqual(closeTab(make(['1', '2'], ['1', '2']), '1').panes, [null, '2'])
  assert.deepEqual(closeTab(make(['1'], ['1']), '1').panes, [null])
})

test('tabs move and stay inside the strip', () => {
  assert.equal(order(moveTab(make(['1', '2', '3'], ['1']), '1', 2)), '231')
  assert.equal(order(moveTab(make(['1', '2', '3'], ['1']), '3', -5)), '312')
})

test('more panes pick up hidden tabs, fewer keep the focused one', () => {
  const four = setPaneCount(make(['1', '2', '3'], ['2']), 4)
  assert.deepEqual(four.panes, ['2', '1', '3', null])
  const one = setPaneCount({ ...four, focused: 2 }, 1)
  assert.deepEqual([one.panes, one.focused], [['3'], 0])
  const two = setPaneCount(make(['1', '2'], [null, '1', null, '2'], 3), 2)
  assert.deepEqual([two.panes, two.focused], [['1', '2'], 1])
})

test('removing an account closes only its tabs', () => {
  const ws = { ...make([], ['1', '2']), tabs: [tab('1', 'a'), tab('2', 'b'), tab('3', 'a')] }
  const left = removeAccount(ws, 'a')
  assert.equal(order(left), '2')
  assert.deepEqual(left.panes, [null, '2'])
  assert.deepEqual(left.accounts.map((a) => a.id), ['b'])
})

test('a damaged file is repaired', () => {
  assert.deepEqual(reviveWorkspace('nonsense'), emptyWorkspace())
  const ws = reviveWorkspace({
    accounts: [account('a'), { id: 4 }, null], tabs: [tab('1'), tab('2', 'gone')], panes: ['1', '1', '2', 7, '1'], focused: 9, ratio: 50,
  })
  assert.deepEqual([order(ws), ws.panes, ws.focused, ws.ratio], ['1', ['1', null, null, null], 0, 0.75])
})
