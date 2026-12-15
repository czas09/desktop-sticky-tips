import assert from 'node:assert/strict'
import { commitMarkers, parseTrees } from '../src/gitGraph.ts'

const trees = parseTrees('worktree D:/repo\0HEAD a\0branch refs/heads/main\0\0' +
  'worktree D:/feature one\0HEAD a\0branch refs/heads/feat/one\0\0' +
  'worktree D:/other\0HEAD b\0detached\0\0')
const [first, second, third] = commitMarkers({
  head: 'a', branch: 'main', commits: [
    { id: 'a', refs: 'tag: refs/tags/v1, refs/remotes/origin/main, refs/heads/free, refs/heads/feat/one, HEAD -> refs/heads/main' },
    { id: 'b', refs: 'refs/remotes/origin/free' },
    { id: 'c', refs: '' }
  ]
}, trees)
assert.equal(first.refs.length, 5)
assert.deepEqual(first.badges.map(b => b.label), ['main', 'feat/one', 'free', 'v1'])
assert.ok(first.badges[0].current && first.badges[0].origin)
assert.deepEqual(first.badges[1].paths, ['D:/feature one'])
assert.deepEqual(first.badges[2].paths, [])
assert.match(first.title, /origin\/main/)
assert.deepEqual(second.badges[0].paths, ['D:/other'])
assert.equal(second.badges[1].kind, '远程')
assert.deepEqual(third.badges, [])
