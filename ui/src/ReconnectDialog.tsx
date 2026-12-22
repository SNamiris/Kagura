import { useEffect, useRef, useState } from 'react'
import { FolderInput, FolderOpen } from 'lucide-react'
import { api, errorText } from './api'
import type { LibraryStats } from './generated/LibraryStats'

export function ReconnectDialog({ source, close, setWorking, reconnected }: {
  source: string, close: () => void, setWorking: (value: boolean) => void, reconnected: (stats: LibraryStats) => void,
}) {
  const modal = useRef<HTMLDialogElement>(null)
  const inFlight = useRef(false)
  const [target, setTarget] = useState('')
  const [busy, setBusy] = useState<'choose' | 'connect' | null>(null)
  const [error, setError] = useState('')
  const ready = !!target && target !== source

  useEffect(() => {
    const node = modal.current
    node?.showModal()
    return () => node?.close()
  }, [])

  async function run(action: 'choose' | 'connect') {
    if (inFlight.current || (action === 'connect' && !ready)) return
    inFlight.current = true
    setWorking(true)
    setBusy(action)
    try {
      if (action === 'choose') {
        const { root } = await api.choose()
        if (root) {
          setTarget(root)
          setError(root === source ? '请选择与当前库根不同的文件夹。' : '')
        }
      } else {
        setError('')
        reconnected(await api.reconnect(source, target))
      }
    } catch (e: unknown) {
      setError(errorText(e))
    } finally {
      inFlight.current = false
      setWorking(false)
      setBusy(null)
    }
  }

  return <dialog ref={modal} className="check-dialog reconnect-dialog" aria-labelledby="reconnect-title" closedby={busy ? 'none' : 'closerequest'}
    aria-describedby="reconnect-help" onCancel={e => { e.preventDefault(); if (!inFlight.current) close() }}>
    <div className="panel-heading"><h2 id="reconnect-title"><FolderInput size={18}/>重定向库根</h2></div>
    <div className="check-content">
      <p id="reconnect-help">请先自行移动整个库，再选择新位置。Kagura 只更新库根并沿用原索引，不会移动或复制文件。</p>
      <dl className="reconnect-paths">
        <dt>原库根</dt><dd>{source}</dd>
        <dt>新库根</dt><dd>{target || '尚未选择'}</dd>
      </dl>
      <div className="reconnect-target">
        <button autoFocus disabled={!!busy} onClick={() => void run('choose')}><FolderOpen size={15}/>
          {busy === 'choose' ? '正在选择…' : target ? '重新选择' : '选择文件夹'}</button>
        <span>选择包含 Library 的上一级文件夹。</span>
      </div>
      <p>连接前会核对资产清单、相对路径、文件大小和修改时间。核对期间请勿修改库文件。</p>
    </div>
    {error && <p className="reconnect-feedback edit-error" role="alert">{error}</p>}
    {busy === 'connect' && <p className="reconnect-feedback loading" role="status"><span className="spinner"/>
      正在核对资产库，请勿关闭窗口。</p>}
    <div className="dialog-actions">
      <button disabled={!!busy} onClick={close}>取消</button>
      <button className="primary" disabled={!!busy || !ready} onClick={() => void run('connect')}>核对并连接</button>
    </div>
  </dialog>
}
