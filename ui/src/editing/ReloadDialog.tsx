import { useEffect, useRef } from 'react'
import type { EditFields } from './AssetEditor'

function values(fields: EditFields) {
  return [
    fields.rating ? `${fields.rating} / 5` : '未评分',
    fields.tags.join('、') || '无',
    fields.note || '无',
    fields.url || '无',
  ]
}

export function ReloadDialog({ latest, merged, cancel, accept }: {
  latest: EditFields, merged: EditFields, cancel: () => void, accept: (keep: boolean) => void,
}) {
  const modal = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const node = modal.current
    node?.showModal()
    return () => node?.close()
  }, [])
  const saved = values(latest)
  const draft = values(merged)
  return <dialog ref={modal} className="check-dialog reload-dialog" aria-labelledby="reload-title"
    onCancel={e => { e.preventDefault(); cancel() }}>
    <div className="check-content">
      <h2 id="reload-title">已读取最新版本</h2>
      <p>放弃草稿会载入磁盘版本。保留修改会在新版中沿用你改过的字段和增删的标签。请核对后再保存。</p>
      <table>
        <thead><tr><th>字段</th><th>磁盘版本</th><th>保留修改后</th></tr></thead>
        <tbody>{['评分', '标签', '简评', '来源链接'].map((label, i) =>
          <tr key={label}><th scope="row">{label}</th><td>{saved[i]}</td><td>{draft[i]}</td></tr>)}</tbody>
      </table>
    </div>
    <div className="dialog-actions">
      <button type="button" autoFocus onClick={cancel}>取消</button>
      <button type="button" onClick={() => accept(false)}>放弃草稿</button>
      <button type="button" className="primary" onClick={() => accept(true)}>保留我的修改</button>
    </div>
  </dialog>
}
