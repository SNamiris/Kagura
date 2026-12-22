// The browser installs this bridge before the production module mounts.
export function mockDesktop() {
  const root = 'Z:\\synthetic-kagura-offline'
  const callbacks = [], listeners = new Map(), snapshots = new Map()
  const parse = { root, generation: 1, phase: 'running', total: 1, cached: 0, processed: 0, failed: 0, error: null }
  const state = {
    root, version: 1, reads: 0, opens: [], edits: [], pages: [], exports: [],
    conflict: false, failOpen: false, failRead: false, holdRead: false, extraTags: [],
    groups: Array.from({ length: 15 }, (_, i) => `group-${i + 1}`),
    finishParsing() {
      listeners.get('parse-progress')({ payload: { ...parse, phase: 'complete', processed: 1, failed: 1 } })
    },
  }

  function asset(v) {
    return {
      summary: { id: 'item', asset_type: 'model', name: `model-${v}`, rel_dir: 'fixture', rating: v },
      manifest: { note: `note-${v}`, tags: [`tag-${v}`, ...state.extraTags], rating: v, source: { url: `https://example.invalid/${v}` } },
      base_hash: `hash-${v}`, absolute_path: root + '\\fixture', file_count: 1, total_bytes: 128,
      outgoing: [], incoming: [], audio_files: [], motion_info: [],
      model_info: [{ file: 'example.pmx', parse_error: { section: 'head', offset: 2, message: `parse-${v}` } }],
    }
  }

  function report({ limit, offset, snapshotId, section }) {
    state.pages.push(snapshotId)
    if (snapshotId && snapshotId === state.expired) throw { code: 'report_expired', message: 'Expired' }
    if (snapshotId && !snapshots.has(snapshotId)) snapshots.set(snapshotId, [...state.groups])
    const groups = snapshots.get(snapshotId) ?? state.groups
    const ids = section === 'cross' ? groups : []
    const counts = { groups: groups.length, files: groups.length * 2, reclaim_bytes: groups.length * 1024 }
    return {
      total: ids.length, asset_groups: [], subsets: [],
      file_groups: ids.slice(offset, offset + limit).map(hash => ({
        hash, size: 1024, reclaim_bytes: 1024,
        copies: ['a', 'b'].map(id => ({ asset: { id, name: id, rel_dir: id }, rel: hash + '.pmx', exclusions: [] })),
      })),
      summary: {
        total_files: 40, hashed_files: counts.files, total_assets: 2, complete_assets: 0, excluded_files: 0,
        all: counts, cross: counts, within: { groups: 0, files: 0, reclaim_bytes: 0 },
        identical_groups: 0, identical_assets: 0, subset_pairs: 0, extensions: [],
      },
    }
  }

  async function invoke(command, args) {
    switch (command) {
      case 'plugin:event|listen':
        listeners.set(args.event, callbacks[args.handler])
        return args.handler
      case 'plugin:event|unlisten': return listeners.delete(args.event)
      case 'get_settings': return { root }
      case 'open_library':
        state.opens.push([args.root, args.restore])
        if (state.failOpen && state.opens.length === 1) throw { code: 'index', message: 'startup-failed' }
        return { root, total: 1, last_scan: 1, counts: { model: 1 } }
      case 'parse_status': return parse
      case 'hash_status': return {
        root, phase: 'idle', generation: 1, threads: 1, total_files: 40, completed_files: 30, cached_files: 30,
        total_bytes: 40960, completed_bytes: 30720, cached_bytes: 30720, bytes_per_second: 0, eta_seconds: null, error: null,
      }
      case 'dedup_page': return report(args)
      case 'export_duplicates':
        state.exports.push(args.snapshotId)
        return { path: null }
      case 'search': return { total: 1, items: [asset(1).summary], used_like: false }
      case 'get_asset':
        state.reads++
        if (state.holdRead) await new Promise(resolve => { state.releaseRead = resolve })
        if (state.failRead) throw { code: 'io', message: 'read-failed' }
        return asset(state.version)
      case 'suggest_tags': return []
      case 'open_folder': throw { code: 'io', message: 'folder-failed' }
      case 'edit_asset':
        state.edits.push(args)
        if (state.conflict && state.edits.length === 1) throw { code: 'conflict', message: 'Conflict' }
        return {}
      default: throw Error(`Unexpected desktop command: ${command}`)
    }
  }

  window.isTauri = true
  window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: 'main' } }, invoke,
    transformCallback: fn => callbacks.push(fn) - 1 }
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: name => listeners.delete(name) }
  // Headless Chromium's virtual clock can advance without a frame.
  window.requestAnimationFrame = fn => setTimeout(() => fn(performance.now()), 16)
  window.cancelAnimationFrame = clearTimeout
  return state
}
