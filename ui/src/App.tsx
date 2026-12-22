import { useCallback, useEffect, useRef, useState } from 'react'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Activity, Copy, Disc3, FolderOpen, History, LibraryBig, RefreshCw, Search, ShieldCheck, SlidersHorizontal, X } from 'lucide-react'
import { api, errorText } from './api'
import { Catalog } from './catalog/Catalog'
import { CheckDialog } from './CheckDialog'
import { Details } from './details/Details'
import { DiscardDialog } from './editing/DiscardDialog'
import { Duplicates } from './duplicates/Duplicates'
import { EditHistory } from './editing/EditHistory'
import { ReconnectDialog } from './ReconnectDialog'
import type { EditStatus } from './editing/AssetEditor'
import { Sidebar } from './catalog/Sidebar'
import { useParseStatus } from './useParseStatus'
import { defaultSort, emptyFilters, number } from './presentation'
import type { LibraryStats } from './generated/LibraryStats'
import './App.css'
import './editing/editing.css'

export default function App() {
  const [library, setLibrary] = useState<LibraryStats>()
  const [busy, setBusy] = useState<'open' | 'rescan' | 'choose' | null>(isTauri() ? 'open' : null)
  const [message, setMessage] = useState('')
  const [error, setError] = useState('')
  const [input, setInput] = useState('')
  const [query, setQuery] = useState('')
  const [filters, setFilters] = useState(emptyFilters)
  const [sort, setSort] = useState(defaultSort)
  const [view, setView] = useState<'grid' | 'list'>('grid')
  const [revision, setRevision] = useState(0)
  const [scanCycle, setScanCycle] = useState(0)
  const parsed = useParseStatus(library?.root, scanCycle)
  const job = parsed?.status
  const parseActive = job?.phase === 'running'
  const parseIssue = parsed?.error ?? (job?.phase === 'failed' ? job.error || '任务中断' : null)
  const parsedFilter = filters.missing_textures || filters.nonstandard_bones
  const [history, setHistory] = useState<string[]>([])
  const [checking, setChecking] = useState(false)
  const [duplicates, setDuplicates] = useState(false)
  const [recent, setRecent] = useState(false)
  const [reconnecting, setReconnecting] = useState(false)
  const [savedRoot, setSavedRoot] = useState('')
  const [discardPrompt, setDiscardPrompt] = useState(false)
  const [detailRevision, setDetailRevision] = useState(0)
  const editStatus = useRef<EditStatus>('clean')
  const working = useRef(false)
  const setWorking = (value: boolean) => { working.current = value }
  const pending = useRef<(() => void) | null>(null)
  const [filtersVisible, setFiltersVisible] = useState(false)
  const searchBox = useRef<HTMLInputElement>(null)
  const selected = history.at(-1) ?? null
  const clearDetails = useCallback(() => setHistory([]), [])
  const onStatus = useCallback((status: EditStatus) => { editStatus.current = status }, [])
  const guard = useCallback((action: () => void) => {
    if (editStatus.current === 'saving' || working.current) return
    if (editStatus.current === 'dirty') {
      if (pending.current) return
      pending.current = action
      setDiscardPrompt(true)
    } else {
      action()
    }
  }, [])

  function resolveDiscard(discard: boolean) {
    const action = pending.current
    pending.current = null
    setDiscardPrompt(false)
    if (discard && action) {
      onStatus('clean')
      setDetailRevision(n => n + 1)
      action()
    }
  }

  useEffect(() => {
    if (!isTauri()) return
    const desktop = getCurrentWindow()
    const listener = desktop.onCloseRequested(event => {
      if (editStatus.current === 'clean' && !working.current) return
      event.preventDefault()
      guard(() => { void desktop.destroy().catch((e: unknown) => setError(errorText(e))) })
    })
    return () => { void listener.then(unlisten => unlisten()) }
  }, [guard])
  useEffect(() => {
    const beforeUnload = (e: BeforeUnloadEvent) => {
      if (editStatus.current !== 'clean' || working.current) e.preventDefault()
    }
    window.addEventListener('beforeunload', beforeUnload)
    return () => window.removeEventListener('beforeunload', beforeUnload)
  }, [])

  useEffect(() => {
    if (!isTauri()) return
    let active = true
    api.settings().then(async settings => {
      if (!active || !settings.root) return
      try {
        const stats = await api.open(settings.root, true)
        if (active) setLibrary(stats)
      } catch (e: unknown) {
        if (active) setSavedRoot(settings.root)
        throw e
      }
    }).catch((e: unknown) => { if (active) setError(errorText(e)) })
      .finally(() => { if (active) setBusy(null) })
    return () => { active = false }
  }, [])
  useEffect(() => {
    const timer = setTimeout(() => setQuery(input.trim()), 200)
    return () => clearTimeout(timer)
  }, [input])
  useEffect(() => {
    const keys = (event: KeyboardEvent) => {
      if (document.querySelector('dialog[open]') || event.isComposing) return
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        searchBox.current?.focus()
        searchBox.current?.select()
      } else if (event.key === 'Escape') {
        event.preventDefault()
        guard(() => { clearDetails(); setFiltersVisible(false) })
      }
    }
    window.addEventListener('keydown', keys)
    return () => window.removeEventListener('keydown', keys)
  }, [guard, clearDetails])

  async function retrySaved() {
    setError(''); setBusy('open')
    try {
      setLibrary(await api.open(savedRoot, true))
      setSavedRoot('')
    } catch (e: unknown) { setError(errorText(e)) } finally { setBusy(null) }
  }
  async function choose() {
    setDetailRevision(n => n + 1)
    setError('')
    setMessage('')
    setBusy('choose')
    try {
      const selection = await api.choose()
      if (!selection.root) return
      setBusy('open')
      const stats = await api.open(selection.root)
      setLibrary(stats)
      setSavedRoot('')
      setScanCycle(n => n + 1)
      setInput(''); setQuery(''); setFilters(emptyFilters); clearDetails(); setFiltersVisible(false)
      setRevision(n => n + 1)
    } catch (e: unknown) { setError(errorText(e)) } finally { setBusy(null) }
  }
  function reconnected(stats: LibraryStats) {
    setLibrary(stats)
    setSavedRoot('')
    setRevision(n => n + 1)
    setReconnecting(false)
    setFiltersVisible(false)
    setError('')
    setMessage('已连接到新库根，沿用原索引。')
  }
  async function rescan() {
    setDetailRevision(n => n + 1)
    setError(''); setBusy('rescan'); setMessage('')
    try {
      const changes = await api.rescan()
      setScanCycle(n => n + 1)
      setLibrary(await api.stats())
      setRevision(n => n + 1)
      const changed = changes.inserted || changes.updated || changes.deleted || changes.files_changed || changes.files_deleted
      setMessage(changed ? `新增 ${changes.inserted}，更新 ${changes.updated}，移除 ${changes.deleted}，文件变更 ${changes.files_changed}，文件移除 ${changes.files_deleted}` : '重新扫描完成，资产库无变化')
    } catch (e: unknown) { setError(errorText(e)) } finally { setBusy(null) }
  }
  const follow = (id: string) => guard(() => setHistory(old => old.at(-1) === id ? old : [...old, id]))
  function refreshAfterEdit(notice: string) {
    onStatus('clean')
    setRevision(n => n + 1)
    setError('')
    setMessage(notice)
  }
  const loading = busy === 'open' ? '正在打开资产库并更新索引…' : busy === 'rescan' ? '正在扫描资产库…' : '正在选择库文件夹…'

  return <main className={'library-app' + (filtersVisible ? ' filters-open' : '') + (selected ? ' has-detail' : '')}>
    <header className="topbar">
      <div className="brand"><span className="brand-mark"><Disc3 size={24} strokeWidth={1.65}/></span><span lang="en">Kagura</span></div>
      {library && <><div className="search-box"><Search size={17}/><input aria-label="搜索资产" placeholder="搜索资产、作者、标签…" value={input} onChange={e => setInput(e.target.value)} ref={searchBox}/>
        {input ? <button className="icon-button" aria-label="清空搜索" onClick={() => { setInput(''); searchBox.current?.focus() }}><X size={14}/></button> : <kbd>Ctrl K</kbd>}</div>
        <div className="top-actions"><button aria-label="重复" title="重复" onClick={() => setDuplicates(true)} disabled={!!busy}><Copy size={16}/><span>重复</span></button>
          <button aria-label="最近修改" title="最近修改" onClick={() => setRecent(true)} disabled={!!busy}><History size={16}/><span>最近修改</span></button>
          <button aria-label="库检查" title="库检查" onClick={() => setChecking(true)} disabled={!!busy}><ShieldCheck size={16}/><span>库检查</span></button>
          <button aria-label="重新扫描" title="重新扫描" onClick={() => guard(() => { void rescan() })} disabled={!!busy}><RefreshCw size={15}/><span>重新扫描</span></button>
          <button className="mobile-filter icon-button" aria-label="显示筛选" aria-pressed={filtersVisible} onClick={() => setFiltersVisible(v => !v)}><SlidersHorizontal size={16}/></button></div></>}
    </header>
    {(error || (library && (busy || message))) && <div className={error ? 'app-notice error-box' : 'app-notice'} role={error ? 'alert' : 'status'}>
      {busy && <span className="spinner"/>}<span data-testid={busy ? 'library-busy' : undefined}>{error || (busy ? loading : message)}</span>
      {!busy && <button className="icon-button" aria-label="关闭提示" onClick={() => { setError(''); setMessage('') }}><X size={14}/></button>}</div>}
    {library ? <div className="workspace">
      <Sidebar stats={library} filters={filters} onChange={setFilters} choose={() => guard(() => { void choose() })}
        reconnect={() => guard(() => setReconnecting(true))} busy={!!busy}/>
      <Catalog key={JSON.stringify([query, filters, sort, revision, parsedFilter && parsed?.revision])} query={query} filters={filters} sort={sort} setSort={setSort}
        parsingMatches={parsedFilter && parseActive}
        view={view} setView={setView} selected={selected} open={id => {
          if (id !== selected) guard(() => { setHistory([id]); setFiltersVisible(false) })
        }}/>
      {selected && <Details key={[selected, revision, detailRevision].join(':')} id={selected} close={() => guard(clearDetails)} follow={follow}
        parseRevision={parsed?.revision ?? 0}
        canEdit={!busy} guard={guard} onStatus={onStatus} saved={() => refreshAfterEdit('已保存修改')}
        back={history.length > 1 ? () => guard(() => setHistory(old => old.slice(0, -1))) : undefined}/>}
    </div> : <section className="welcome"><div className="welcome-inner"><span className="welcome-icon"><LibraryBig size={36} strokeWidth={1.4}/></span>
      <h1>打开资产库</h1><p>{savedRoot ? '如果已移动整个库，请重定向库根以保留原索引。' :
        isTauri() ? '选择包含 Library 文件夹的库根目录。' : '请在 Kagura 桌面窗口中打开本地资产库。'}</p>
      {busy ? <p className="loading" role="status" data-testid="library-busy"><span className="spinner"/>{loading}</p>
        : <>{savedRoot && <>
          <button className="primary" title={savedRoot} onClick={() => void retrySaved()}><RefreshCw size={16}/>重试已保存库</button>
          <button aria-haspopup="dialog" onClick={() => setReconnecting(true)}>重定向库根</button></>}
          <button className={savedRoot ? undefined : 'primary'} disabled={!isTauri()} onClick={() => void choose()}>
            <FolderOpen size={17}/>{savedRoot ? '打开其他库' : '选择库文件夹'}</button></>}</div></section>}
    <footer className="statusbar"><span title={library?.root}><FolderOpen size={13}/>{library?.root ?? '尚未连接资产库'}</span>
      {library && <><span>{number(library.total)} 份资产</span>
        {parseActive && <span className="parse-status">{job.total
          ? `解析文件 ${number(job.cached + job.processed)} / ${number(job.total)}`
          : '正在核对解析清单…'}
          <progress aria-label="文件解析进度" value={job.total ? job.cached + job.processed : undefined} max={job.total || 1}/></span>}
        {parseIssue ? <span className="parse-status parse-status-error" role="alert" title={parseIssue}>解析中断，可重新扫描</span>
          : job?.phase === 'complete' && job.failed > 0 && <span className="parse-status" title="打开文件所属资产的详情可查看失败原因">本次解析失败 {number(job.failed)} 个文件</span>}
        <span className="last-scan"><Activity size={13}/>上次扫描 {new Date(library.last_scan * 1000).toLocaleString('zh-CN',{hour12:false})}</span></>}</footer>
    {checking && <CheckDialog close={() => setChecking(false)}/>}
    {duplicates && library && <Duplicates root={library.root} close={() => setDuplicates(false)}/>}
    {reconnecting && <ReconnectDialog source={library?.root ?? savedRoot}
      close={() => setReconnecting(false)} setWorking={setWorking} reconnected={reconnected}/>}
    {recent && <EditHistory close={() => setRecent(false)} guard={guard} setWorking={setWorking}
      restored={() => refreshAfterEdit('已撤回修改')}/>}
    {discardPrompt && <DiscardDialog keep={() => resolveDiscard(false)} discard={() => resolveDiscard(true)}/>}
  </main>
}
