const find = selector => document.querySelector(selector)
const all = selector => [...document.querySelectorAll(selector)]
const delay = () => new Promise(resolve => setTimeout(resolve, 16))

function check(ok, message) {
  if (!ok) throw Error(message)
}
function equal(actual, expected, label) {
  const value = JSON.stringify(actual), wanted = JSON.stringify(expected)
  check(value === wanted, `${label}: expected ${wanted}, received ${value}`)
}
async function until(read, label) {
  for (let i = 0; i < 90; i++) {
    const value = read()
    if (value) return value
    await delay()
  }
  throw Error(`Timed out waiting for ${label}`)
}
async function click(selector, label) {
  const button = await until(() => label
    ? all(selector + ' button').find(b => b.textContent.trim() === label)
    : find(selector), label ?? selector)
  check(!button.matches(':disabled'), `Disabled: ${label ?? selector}`)
  button.click()
  await delay()
}
async function type(selector, value) {
  const field = find(selector)
  check(field && !field.matches(':disabled') && !field.readOnly, `Cannot edit ${selector}`)
  field.focus()
  // React tracks assignments to the element's own value property.
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), 'value').set.call(field, value)
  field.dispatchEvent(new Event('input', { bubbles: true }))
  await delay()
}

const note = '.asset-editor textarea', tags = '#asset-tags', source = 'input[aria-label="来源链接"]'
const stars = 'button[aria-label="4 星"]', save = '.asset-editor button[type="submit"]'
const reload = () => click('.asset-editor', '重新加载')
const choice = label => click('.reload-dialog[open]', label)

async function details() {
  await click('.asset-card[data-asset-id="item"]')
  await until(() => find('.note')?.textContent === 'note-1', 'initial manifest')
}
async function draft() {
  await details()
  await click('.edit-trigger')
  await click(stars)
  await type(note, 'my-draft')
  await type(tags, 'pending')
}
function verifyDraft(version = 1, text = 'my-draft') {
  equal(find(note)?.value, text, 'draft note')
  equal(find(tags).value, 'pending', 'pending tag')
  equal(find(stars).ariaPressed, 'true', 'draft rating')
  equal(find(source).value, `https://example.invalid/${version}`, 'untouched link')
}
async function submit(db, version, expected) {
  const before = db.edits.length
  await click(save)
  await until(() => db.edits.length > before, 'save command')
  equal(db.edits.length, before + 1, 'one write')
  const { baseHash, patch } = db.edits.at(-1)
  equal(baseHash, `hash-${version}`, 'base hash')
  equal(Object.keys(patch).sort(), Object.keys(expected).sort(), 'changed fields')
  for (const key of Object.keys(expected)) equal(patch[key], expected[key], key)
}
async function conflict(db, { changeTags = false, failRead = false } = {}) {
  if (changeTags) db.extraTags = ['common', 'remove']
  await draft()
  if (changeTags) {
    await click('button[aria-label="移除标签 remove"]')
    await type(tags, 'added')
    await click('button[aria-label="添加当前标签"]')
    await type(tags, 'pending')
  }
  db.conflict = true
  db.failRead = failRead
  db.version = 2
  await click(save)
  equal(db.edits[0].baseHash, 'hash-1', 'original hash')
  db.holdRead = true
  await reload()
  await until(() => db.releaseRead, 'reload request')
  verifyDraft()
  check(!find('dialog[open]'), 'Prompt shown before the read completed')
  db.holdRead = false
  db.releaseRead()
  if (!db.failRead) {
    await until(() => find('.reload-dialog[open]'), 'version comparison')
    verifyDraft()
  }
}
async function keep(db, text = 'my-draft', extra = []) {
  await choice('保留我的修改')
  equal(db.edits.length, 1, 'no implicit write')
  verifyDraft(db.version, text)
  await submit(db, db.version, { rating: 4, note: text, tags: [`tag-${db.version}`, ...extra, 'pending'] })
}
async function continueEditing() {
  verifyDraft()
  await type(note, 'still-editable')
  verifyDraft(1, 'still-editable')
  check(find(save).disabled, 'A conflicted draft must not be submitted')
}
async function verifyDetails(db, version) {
  await until(() => find('.parse-failure')?.textContent.includes('parse-2'), 'new parse information')
  equal(find('.note').textContent, `note-${version}`, 'visible manifest')
  equal(find('.details .detail-title h2').textContent, `model-${version}`, 'summary')
  await click('.edit-trigger')
  await click(stars)
  await submit(db, version, { rating: 4 })
}

export const scenarios = {
  async '冲突后读取失败仍可编辑，关闭前需确认，重试可保存'(db) {
    await conflict(db, { failRead: true })
    await until(() => find('.details')?.textContent.includes('read-failed'), 'read failure')
    check(!find('dialog[open]'), 'Unexpected prompt after failure')
    await continueEditing()
    await click('button[aria-label="关闭详情"]')
    await click('.discard-dialog[open]', '继续编辑')
    verifyDraft(1, 'still-editable')
    db.failRead = false
    await reload()
    await keep(db, 'still-editable')
  },
  async '取消重载保留草稿，再次重载使用最新版本'(db) {
    await conflict(db)
    await choice('取消')
    await continueEditing()
    db.version = 3
    await reload()
    await keep(db, 'still-editable')
  },
  async '确认放弃草稿后只保存新改动'(db) {
    await conflict(db)
    await choice('放弃草稿')
    equal(db.edits.length, 1, 'no implicit write')
    equal([find(note).value, find(tags).value, find(source).value], ['note-2', '', 'https://example.invalid/2'], 'latest fields')
    equal(find('button[aria-label="2 星"]').ariaPressed, 'true', 'latest rating')
    check(find(save).disabled, 'Discard should leave a clean editor')
    await click(stars)
    await submit(db, 2, { rating: 4 })
  },
  async '保留修改时沿用磁盘上的未改字段'(db) {
    await conflict(db)
    await keep(db)
  },
  async '合并标签增删并保留未确认输入'(db) {
    await conflict(db, { changeTags: true })
    await keep(db, 'my-draft', ['common', 'added'])
  },
  async '打开目录失败后手动重载更新清单、摘要和基准哈希'(db) {
    await details()
    await click('.details', '打开所在文件夹')
    await until(() => find('.details [role=alert]')?.textContent.includes('folder-failed'), 'folder failure')
    db.version = 2
    await click('.details', '重新载入详情')
    await verifyDetails(db, 2)
  },
  async '后台解析不覆盖编辑中的草稿和基准哈希'(db) {
    await draft()
    db.version = 2
    db.finishParsing()
    await until(() => db.reads === 2, 'background read')
    verifyDraft()
    equal(find('.asset-editor h2').textContent, 'model-1', 'editor summary')
    await submit(db, 1, { rating: 4, note: 'my-draft', tags: ['tag-1', 'pending'] })
  },
  async '后台刷新只替换解析信息'(db) {
    await details()
    db.version = 2
    db.finishParsing()
    await verifyDetails(db, 1)
  },
  async '解析失败的两行说明使用 12px 字号'() {
    await details()
    equal(all('.parse-failure p').map(p => getComputedStyle(p).fontSize), ['12px', '12px'], 'font sizes')
  },
  async '启动失败后按原路径重试恢复'(db) {
    db.failOpen = true
    await until(() => find('.app-notice')?.textContent.includes('startup-failed'), 'startup failure')
    await click('.welcome', '重试已保存库')
    await until(() => find('.workspace'), 'workspace after retry')
    equal(db.opens, [[db.root, true], [db.root, true]], 'open_library')
    check(!find('.welcome, .app-notice.error-box'), 'Stale startup error')
  },
  async '报告翻页、换页签与导出复用版本，过期、刷新及改选项返回新报告首页'(db) {
    const snapshot = () => db.pages.at(-1)
    const rows = () => all('.dedup-digest code').map(el => el.textContent)
    const page = async count => {
      await until(() => rows().length === count, `${count} report rows`)
      return rows()
    }
    const next = () => click('button[aria-label="下一页"]')
    await click('button[aria-label="重复"]')
    await until(() => find('.dedup-overview'), 'overview')
    const initial = snapshot(), original = [...db.groups]
    check(typeof initial === 'string' && initial, 'Missing snapshotId')
    await click('.dedup-tabs', '跨资产文件')
    const first = await page(12)
    db.groups.unshift('new-largest')
    await next()
    equal([...first, ...await page(3)], original, 'retained groups')
    await click('.dedup-actions', '导出 JSON')
    equal(db.exports, [initial], 'exported report')
    await click('.dedup-tabs', '资产内文件')
    await until(() => find('.dedup-empty'), 'empty section')
    await click('.dedup-tabs', '跨资产文件')
    await page(12)
    check(db.pages.every(id => id === initial), 'Lost snapshot on tab change')
    db.expired = initial
    await next()
    await until(() => snapshot() !== initial && find('.dedup-feedback')?.textContent.includes('过期'), 'expiry notice')
    const updated = await page(12), renewed = snapshot()
    await next()
    equal([...updated, ...await page(4)], db.groups, 'all updated groups exactly once')
    equal(snapshot(), renewed, 'renewed snapshot')
    await click('button[aria-label="刷新报告"]')
    await page(12)
    const refreshed = snapshot()
    await next()
    await page(4)
    await click('.dedup-options input[type=checkbox]')
    await page(12)
    equal(new Set([initial, renewed, refreshed, snapshot()].filter(Boolean)).size, 4, 'distinct snapshots')
  },
}
