<script setup lang="ts">
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  CalendarPlus,
  ChevronRight,
  ClipboardPaste,
  Copy,
  Eye,
  EyeOff,
  File,
  FilePlus2,
  FileText,
  Folder,
  FolderOpen,
  FolderPlus,
  Image as ImageIcon,
  LayoutGrid,
  List,
  RefreshCw,
  Scissors,
  Search,
  StickyNote,
  Trash2,
  Upload,
} from 'lucide-vue-next'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import DateBatchModal from '@/components/files/DateBatchModal.vue'
import FileNoteModal from '@/components/files/FileNoteModal.vue'
import ImagePreviewModal from '@/components/files/ImagePreviewModal.vue'
import OrphanNotesModal from '@/components/files/OrphanNotesModal.vue'
import ShapefilePromptModal from '@/components/files/ShapefilePromptModal.vue'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import {
  formatFileSize,
  getFileTagClass,
  isImageExtension,
  MODULE_META,
  type ConflictMode,
  type FileEntry,
  type FileModuleKey,
  type FileNoteItem,
} from '@/types'

const props = defineProps<{
  moduleKey: FileModuleKey
}>()

const store = useAppStore()

const moduleRootPath = ref('')
const currentSubPath = ref('')
const history = ref<string[]>([''])
const historyIndex = ref(0)

const entries = ref<FileEntry[]>([])
const loading = ref(false)
const syncState = ref<'synced' | 'syncing'>('synced')
const filterQuery = ref('')
const viewMode = ref<'list' | 'grid'>('list')
const sortBy = ref<'name' | 'size' | 'modified' | 'type'>('name')
const sortAsc = ref(true)
const includeTemp = ref(store.showTempFiles)

const selectedPaths = ref<Set<string>>(new Set())
const lastSelectedPath = ref<string | null>(null)
const clipboard = ref<{ mode: 'copy' | 'cut'; paths: string[] } | null>(null)

// Inline rename / create modal
const promptModal = ref<{
  title: string
  placeholder: string
  value: string
  onConfirm: (val: string) => Promise<void>
} | null>(null)

// Conflict resolution dialog for copy/move/drop
const conflictDialog = ref<{
  sources: string[]
  destDir: string
  mode: 'copy' | 'move'
  names: string[]
} | null>(null)

// Context menu
const ctxMenu = ref<{ x: number; y: number; entry: FileEntry | null } | null>(null)

// P1 Modals & state
const showDateBatchModal = ref(false)
const noteModalEntry = ref<FileEntry | null>(null)
const orphanNotes = ref<FileNoteItem[]>([])
const showOrphanModal = ref(false)
const cleaningOrphans = ref(false)
const previewEntry = ref<FileEntry | null>(null)
const shapefilePrompt = ref<{
  mode: 'rename' | 'trash'
  mainName: string
  newMainName?: string
  companionNames: string[]
  onOnlyMain: () => Promise<void>
  onWithCompanions: () => Promise<void>
} | null>(null)

// External drag hover state
const isDragOver = ref(false)

let unlistenFs: (() => void) | null = null
let unlistenDrag: (() => void) | null = null

const meta = computed(() => MODULE_META[props.moduleKey])
const isBatchModule = computed(
  () => props.moduleKey === 'feedback' || props.moduleKey === 'delivery',
)
const existingNames = computed(() => entries.value.map((e) => e.name))
const generalTools = computed(() =>
  store.tools.filter((t) => t.enabled && (t.kind === 'general' || t.kind === 'editor')),
)

const currentAbsDir = computed(() => {
  if (!moduleRootPath.value) return ''
  if (!currentSubPath.value) return moduleRootPath.value
  return `${moduleRootPath.value}\\${currentSubPath.value.replace(/\//g, '\\')}`
})

const breadcrumbs = computed(() => {
  const parts = currentSubPath.value
    .split('/')
    .map((s) => s.trim())
    .filter(Boolean)
  const items: Array<{ label: string; subPath: string }> = [
    { label: meta.value.label, subPath: '' },
  ]
  let acc = ''
  for (const p of parts) {
    acc = acc ? `${acc}/${p}` : p
    items.push({ label: p, subPath: acc })
  }
  return items
})

const displayedEntries = computed(() => {
  const q = filterQuery.value.trim().toLowerCase()
  const filtered = q
    ? entries.value.filter(
        (e) =>
          e.name.toLowerCase().includes(q) ||
          (e.note?.toLowerCase().includes(q) ?? false) ||
          (e.tag?.toLowerCase().includes(q) ?? false),
      )
    : [...entries.value]

  filtered.sort((a, b) => {
    if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1
    let cmp = 0
    if (sortBy.value === 'name') {
      cmp = a.name.toLowerCase().localeCompare(b.name.toLowerCase())
    } else if (sortBy.value === 'size') {
      cmp = a.size - b.size
    } else if (sortBy.value === 'modified') {
      cmp = (a.modified_at ?? '').localeCompare(b.modified_at ?? '')
    } else {
      cmp = (a.extension ?? '').localeCompare(b.extension ?? '')
    }
    return sortAsc.value ? cmp : -cmp
  })
  return filtered
})

const previewImages = computed(() =>
  displayedEntries.value.filter((e) => !e.is_dir && isImageExtension(e.extension)),
)

async function refreshOrphanNotes() {
  const project = store.activeProject
  if (!project) {
    orphanNotes.value = []
    return
  }
  try {
    orphanNotes.value = await api.listOrphanNotes(project.id, props.moduleKey)
  } catch {
    orphanNotes.value = []
  }
}

async function loadDir(silent = false) {
  const project = store.activeProject
  if (!project) return
  if (!silent) loading.value = true
  syncState.value = 'syncing'
  try {
    moduleRootPath.value = await api.getModulePath(project.id, props.moduleKey)
    const list = await api.listDir(
      project.id,
      props.moduleKey,
      currentSubPath.value,
      includeTemp.value,
    )
    entries.value = list
    // Keep only still-existing selections
    const valid = new Set(list.map((e) => e.path))
    selectedPaths.value = new Set(
      [...selectedPaths.value].filter((p) => valid.has(p)),
    )
    // Sync active preview entry if metadata changed
    if (previewEntry.value) {
      const updated = list.find((e) => e.path === previewEntry.value!.path)
      if (updated) previewEntry.value = updated
    }
    void refreshOrphanNotes()
  } catch (err) {
    if (!silent) store.showToast(String(err), 'error')
  } finally {
    loading.value = false
    syncState.value = 'synced'
  }
}

function navigateTo(subPath: string, pushHistory = true) {
  currentSubPath.value = subPath
  selectedPaths.value = new Set()
  lastSelectedPath.value = null
  if (pushHistory) {
    history.value = history.value.slice(0, historyIndex.value + 1)
    history.value.push(subPath)
    historyIndex.value = history.value.length - 1
  }
  void loadDir()
}

function goBack() {
  if (historyIndex.value <= 0) return
  historyIndex.value--
  navigateTo(history.value[historyIndex.value], false)
}

function goForward() {
  if (historyIndex.value >= history.value.length - 1) return
  historyIndex.value++
  navigateTo(history.value[historyIndex.value], false)
}

function goUp() {
  if (!currentSubPath.value) return
  const parts = currentSubPath.value.split('/').filter(Boolean)
  parts.pop()
  navigateTo(parts.join('/'))
}

function toggleSort(key: 'name' | 'size' | 'modified' | 'type') {
  if (sortBy.value === key) {
    sortAsc.value = !sortAsc.value
  } else {
    sortBy.value = key
    sortAsc.value = true
  }
}

function handleItemClick(entry: FileEntry, event: MouseEvent) {
  ctxMenu.value = null
  if (event.shiftKey && lastSelectedPath.value) {
    const list = displayedEntries.value
    const i1 = list.findIndex((e) => e.path === lastSelectedPath.value)
    const i2 = list.findIndex((e) => e.path === entry.path)
    if (i1 >= 0 && i2 >= 0) {
      const [start, end] = i1 < i2 ? [i1, i2] : [i2, i1]
      const next = new Set(selectedPaths.value)
      for (let i = start; i <= end; i++) next.add(list[i].path)
      selectedPaths.value = next
      return
    }
  }
  if (event.ctrlKey || event.metaKey) {
    const next = new Set(selectedPaths.value)
    if (next.has(entry.path)) next.delete(entry.path)
    else next.add(entry.path)
    selectedPaths.value = next
  } else {
    selectedPaths.value = new Set([entry.path])
  }
  lastSelectedPath.value = entry.path
}

async function handleItemDblClick(entry: FileEntry) {
  if (entry.is_dir) {
    navigateTo(entry.rel_path)
  } else if (isImageExtension(entry.extension)) {
    previewEntry.value = entry
  } else {
    try {
      await api.openDefault(entry.path)
    } catch (err) {
      store.showToast(String(err), 'error')
    }
  }
}

async function openDefaultApp(entry: FileEntry) {
  try {
    await api.openDefault(entry.path)
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

function openCreateFolder() {
  promptModal.value = {
    title: '新建文件夹',
    placeholder: '请输入文件夹名称',
    value: '新建文件夹',
    onConfirm: async (val) => {
      await api.createFolder(currentAbsDir.value, val)
      await loadDir(true)
    },
  }
}

async function handleCreateDateBatch(payload: {
  folderName: string
  enterAfterCreate: boolean
}) {
  try {
    await api.createFolder(currentAbsDir.value, payload.folderName)
    showDateBatchModal.value = false
    const nextRel = currentSubPath.value
      ? `${currentSubPath.value}/${payload.folderName}`
      : payload.folderName
    store.showToast(`已创建日期批次目录「${payload.folderName}」`, 'success')
    if (payload.enterAfterCreate) {
      navigateTo(nextRel)
    } else {
      await loadDir(true)
    }
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

function openNoteModal(entry?: FileEntry) {
  const target =
    entry ?? entries.value.find((e) => selectedPaths.value.has(e.path))
  if (!target) return
  noteModalEntry.value = target
}

async function handleSaveNote(payload: {
  entry: FileEntry
  note: string
  tag: string | null
}) {
  const project = store.activeProject
  if (!project) return
  try {
    await api.saveFileNote(
      project.id,
      props.moduleKey,
      payload.entry.rel_path,
      payload.note,
      payload.tag,
    )
    noteModalEntry.value = null
    await loadDir(true)
    const cleared = !payload.note && !payload.tag
    store.showToast(cleared ? '已清除备注与标签' : '备注已保存', 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function handleCleanupOrphans() {
  const project = store.activeProject
  if (!project) return
  cleaningOrphans.value = true
  try {
    const count = await api.cleanupOrphanNotes(project.id, props.moduleKey)
    orphanNotes.value = []
    showOrphanModal.value = false
    store.showToast(`已清理 ${count} 条失效备注`, 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    cleaningOrphans.value = false
  }
}

function openCreateFile() {
  promptModal.value = {
    title: '新建空白文件',
    placeholder: '如：说明.md 或 notes.txt',
    value: '新建文档.md',
    onConfirm: async (val) => {
      await api.createEmptyFile(currentAbsDir.value, val)
      await loadDir(true)
    },
  }
}

function openRename(entry?: FileEntry) {
  const target =
    entry ?? entries.value.find((e) => selectedPaths.value.has(e.path))
  if (!target) return
  promptModal.value = {
    title: '重命名',
    placeholder: '请输入新名称',
    value: target.name,
    onConfirm: async (val) => {
      if (val === target.name) return
      if (!target.is_dir && target.extension === 'shp') {
        const companions = await api.findShapefileCompanions(target.path)
        if (companions.length > 0) {
          const companionNames = companions.map(
            (p) => p.split(/[\\/]/).pop() ?? p,
          )
          shapefilePrompt.value = {
            mode: 'rename',
            mainName: target.name,
            newMainName: val,
            companionNames,
            onOnlyMain: async () => {
              await api.renameItem(target.path, val, false)
              await loadDir(true)
              store.showToast('已重命名主文件', 'success')
            },
            onWithCompanions: async () => {
              await api.renameItem(target.path, val, true)
              await loadDir(true)
              store.showToast(
                `已同步重命名 ${companions.length + 1} 个 Shapefile 文件`,
                'success',
              )
            },
          }
          return
        }
      }
      await api.renameItem(target.path, val, false)
      await loadDir(true)
    },
  }
}

async function resolveShapefileAction(withCompanions: boolean) {
  const prompt = shapefilePrompt.value
  if (!prompt) return
  shapefilePrompt.value = null
  try {
    if (withCompanions) {
      await prompt.onWithCompanions()
    } else {
      await prompt.onOnlyMain()
    }
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function submitPrompt() {
  if (!promptModal.value) return
  const val = promptModal.value.value.trim()
  if (!val) return
  try {
    await promptModal.value.onConfirm(val)
    promptModal.value = null
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

function copySelected() {
  if (selectedPaths.value.size === 0) return
  clipboard.value = { mode: 'copy', paths: [...selectedPaths.value] }
  store.showToast(`已复制 ${selectedPaths.value.size} 项`, 'info')
}

function cutSelected() {
  if (selectedPaths.value.size === 0) return
  clipboard.value = { mode: 'cut', paths: [...selectedPaths.value] }
  store.showToast(`已剪切 ${selectedPaths.value.size} 项`, 'info')
}

async function executeTransfer(
  sources: string[],
  destDir: string,
  mode: 'copy' | 'move',
  conflictMode: ConflictMode,
) {
  try {
    if (mode === 'copy') {
      await api.copyItems(sources, destDir, conflictMode)
    } else {
      await api.moveItems(sources, destDir, conflictMode)
    }
    if (mode === 'move') clipboard.value = null
    await loadDir(true)
    store.showToast(
      mode === 'copy' ? `已复制 ${sources.length} 项` : `已移动 ${sources.length} 项`,
      'success',
    )
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

function detectConflicts(sources: string[], destDir: string): string[] {
  // Check against current listing only when transferring into current dir
  if (destDir.toLowerCase() !== currentAbsDir.value.toLowerCase()) return []
  const existing = new Set(entries.value.map((e) => e.name.toLowerCase()))
  return sources
    .map((s) => s.split(/[\\/]/).pop() ?? '')
    .filter((n) => n && existing.has(n.toLowerCase()))
}

async function transferWithConflictCheck(
  sources: string[],
  destDir: string,
  mode: 'copy' | 'move',
) {
  if (!sources.length || !destDir) return
  const conflicts = detectConflicts(sources, destDir)
  if (conflicts.length > 0) {
    conflictDialog.value = { sources, destDir, mode, names: conflicts }
    return
  }
  await executeTransfer(sources, destDir, mode, 'rename')
}

async function resolveConflict(mode: ConflictMode) {
  const c = conflictDialog.value
  if (!c) return
  conflictDialog.value = null
  await executeTransfer(c.sources, c.destDir, c.mode, mode)
}

async function pasteClipboard() {
  if (!clipboard.value || !currentAbsDir.value) return
  await transferWithConflictCheck(
    clipboard.value.paths,
    currentAbsDir.value,
    clipboard.value.mode === 'cut' ? 'move' : 'copy',
  )
}

async function duplicateSelected(entry?: FileEntry) {
  const target = entry?.path ?? [...selectedPaths.value][0]
  if (!target) return
  try {
    await api.duplicateItem(target)
    await loadDir(true)
    store.showToast('已创建副本', 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function executeTrash(paths: string[]) {
  try {
    await api.trashItems(paths)
    selectedPaths.value = new Set()
    await loadDir(true)
    store.showToast(`已将 ${paths.length} 项移至回收站`, 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function trashSelected(entry?: FileEntry) {
  const paths = entry ? [entry.path] : [...selectedPaths.value]
  if (!paths.length) return
  const selectedLower = new Set(paths.map((p) => p.toLowerCase()))
  const shpPaths = paths.filter((p) => p.toLowerCase().endsWith('.shp'))
  if (shpPaths.length > 0) {
    const extraCompanions: string[] = []
    const extraSeen = new Set<string>()
    for (const sp of shpPaths) {
      try {
        const comps = await api.findShapefileCompanions(sp)
        for (const c of comps) {
          const cl = c.toLowerCase()
          if (!selectedLower.has(cl) && !extraSeen.has(cl)) {
            extraSeen.add(cl)
            extraCompanions.push(c)
          }
        }
      } catch {
        // Ignore lookup errors and proceed with normal trash
      }
    }
    if (extraCompanions.length > 0) {
      const mainLabel =
        paths.length === 1
          ? paths[0].split(/[\\/]/).pop() ?? paths[0]
          : `${shpPaths.map((p) => p.split(/[\\/]/).pop() ?? p).join('、')}`
      shapefilePrompt.value = {
        mode: 'trash',
        mainName: mainLabel,
        companionNames: extraCompanions.map((p) => p.split(/[\\/]/).pop() ?? p),
        onOnlyMain: () => executeTrash(paths),
        onWithCompanions: () => executeTrash([...paths, ...extraCompanions]),
      }
      return
    }
  }
  await executeTrash(paths)
}

async function handleImport(directory: boolean) {
  const selected = await open({
    directory,
    multiple: !directory,
    title: directory ? '选择要导入的文件夹' : '选择要导入的文件',
  })
  if (!selected) return
  const sources = Array.isArray(selected) ? selected : [selected]
  await transferWithConflictCheck(sources, currentAbsDir.value, store.dropMode)
}

async function openWithTool(toolId: string, targetPath: string) {
  ctxMenu.value = null
  try {
    await api.launchTool(toolId, targetPath)
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

function showContextMenu(event: MouseEvent, entry: FileEntry | null) {
  event.preventDefault()
  if (entry && !selectedPaths.value.has(entry.path)) {
    selectedPaths.value = new Set([entry.path])
    lastSelectedPath.value = entry.path
  }
  ctxMenu.value = { x: event.clientX, y: event.clientY, entry }
}

// Internal drag onto subfolder or cross-module tab
function onRowDragStart(event: DragEvent, entry: FileEntry) {
  const paths = selectedPaths.value.has(entry.path)
    ? [...selectedPaths.value]
    : [entry.path]
  event.dataTransfer?.setData('application/x-projecthub-paths', JSON.stringify(paths))
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
  }
  if (store.activeProjectId) {
    store.draggingFiles = {
      projectId: store.activeProjectId,
      sourceModuleKey: props.moduleKey,
      paths,
    }
  }
}

function onRowDragEnd() {
  store.draggingFiles = null
}

async function onFolderDrop(event: DragEvent, folder: FileEntry) {
  store.draggingFiles = null
  if (!folder.is_dir) return
  const raw = event.dataTransfer?.getData('application/x-projecthub-paths')
  if (!raw) return
  try {
    const sources = JSON.parse(raw) as string[]
    if (!sources.includes(folder.path)) {
      await executeTransfer(sources, folder.path, 'move', 'rename')
    }
  } catch {
    // ignore
  }
}

function handleKeyDown(event: KeyboardEvent) {
  // Ignore when typing in inputs or modals
  const tag = (event.target as HTMLElement | null)?.tagName
  if (
    tag === 'INPUT' ||
    tag === 'TEXTAREA' ||
    promptModal.value ||
    conflictDialog.value ||
    showDateBatchModal.value ||
    noteModalEntry.value ||
    showOrphanModal.value ||
    previewEntry.value ||
    shapefilePrompt.value
  ) {
    return
  }
  if (event.key === 'F2') {
    event.preventDefault()
    openRename()
  } else if (event.key === 'Delete') {
    event.preventDefault()
    void trashSelected()
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'c') {
    event.preventDefault()
    copySelected()
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'x') {
    event.preventDefault()
    cutSelected()
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'v') {
    event.preventDefault()
    void pasteClipboard()
  }
}

function closeContextMenu() {
  ctxMenu.value = null
}

async function consumePendingNav() {
  const nav = store.pendingFileNav
  if (!nav || nav.moduleKey !== props.moduleKey) return
  store.pendingFileNav = null
  filterQuery.value = ''
  currentSubPath.value = nav.subPath
  history.value = nav.subPath ? ['', nav.subPath] : ['']
  historyIndex.value = history.value.length - 1
  await loadDir()
  if (nav.selectRelPath) {
    const target = entries.value.find(
      (e) => e.rel_path.toLowerCase() === nav.selectRelPath!.toLowerCase(),
    )
    if (target) {
      selectedPaths.value = new Set([target.path])
      lastSelectedPath.value = target.path
      await nextTick()
      const el = document.querySelector(
        `[data-rel-path="${CSS.escape(target.rel_path)}"]`,
      )
      el?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
    }
  }
}

watch(
  () => [store.activeProjectId, props.moduleKey],
  () => {
    if (store.pendingFileNav?.moduleKey === props.moduleKey) {
      void consumePendingNav()
      return
    }
    currentSubPath.value = ''
    history.value = ['']
    historyIndex.value = 0
    selectedPaths.value = new Set()
    void loadDir()
  },
)

watch(
  () => store.pendingFileNav,
  () => {
    void consumePendingNav()
  },
)

watch(
  () => store.fileRefreshTick,
  () => {
    void loadDir(true)
  },
)

watch(includeTemp, () => {
  void loadDir(true)
})

onMounted(async () => {
  includeTemp.value = store.showTempFiles
  if (store.pendingFileNav?.moduleKey === props.moduleKey) {
    await consumePendingNav()
  } else {
    await loadDir()
  }
  window.addEventListener('keydown', handleKeyDown)
  window.addEventListener('click', closeContextMenu)

  unlistenFs = await api.onFsChanged((payload) => {
    if (payload.project_id !== store.activeProjectId) return
    const curNorm = currentAbsDir.value.toLowerCase()
    const affected = payload.paths.some((p) => {
      const lower = p.toLowerCase()
      return lower.startsWith(curNorm) || curNorm.startsWith(lower)
    })
    if (affected) {
      void loadDir(true)
    }
  })

  try {
    let hasExternalDrag = false
    unlistenDrag = await getCurrentWebview().onDragDropEvent(async (event) => {
      if (event.payload.type === 'enter') {
        if (event.payload.paths.length > 0) {
          hasExternalDrag = true
          isDragOver.value = true
        }
      } else if (event.payload.type === 'over') {
        if (hasExternalDrag) {
          isDragOver.value = true
        }
      } else if (event.payload.type === 'leave') {
        hasExternalDrag = false
        isDragOver.value = false
      } else if (event.payload.type === 'drop') {
        hasExternalDrag = false
        isDragOver.value = false
        if (event.payload.paths.length > 0 && currentAbsDir.value) {
          await transferWithConflictCheck(
            event.payload.paths,
            currentAbsDir.value,
            store.dropMode,
          )
        }
      }
    })
  } catch (err) {
    console.error('onDragDropEvent registration failed:', err)
    store.showToast(`拖拽监听初始化失败: ${String(err)}`, 'error')
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleKeyDown)
  window.removeEventListener('click', closeContextMenu)
  unlistenFs?.()
  unlistenDrag?.()
})
</script>

<template>
  <div
    class="relative flex h-full flex-col bg-slate-50 dark:bg-slate-950"
    @contextmenu="showContextMenu($event, null)"
  >
    <!-- Drop overlay -->
    <div
      v-if="isDragOver"
      class="pointer-events-none absolute inset-2 z-40 flex items-center justify-center rounded-xl border-2 border-dashed border-blue-500 bg-blue-50/80 text-sm font-semibold text-blue-700 backdrop-blur-[1px] dark:bg-blue-950/70 dark:text-blue-200"
    >
      松开以{{ store.dropMode === 'copy' ? '复制' : '移动' }}到「{{
        breadcrumbs[breadcrumbs.length - 1]?.label
      }}」
    </div>

    <!-- Toolbar -->
    <div
      class="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 bg-white px-4 py-2.5 dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex flex-wrap items-center gap-1.5">
        <button
          v-if="isBatchModule"
          type="button"
          class="inline-flex items-center gap-1 rounded-md bg-emerald-600 px-2.5 py-1.5 text-xs font-medium text-white shadow-xs hover:bg-emerald-700"
          title="按 YYYY-MM-DD_备注 快速创建批次目录"
          @click="showDateBatchModal = true"
        >
          <CalendarPlus class="h-3.5 w-3.5" />
          日期批次
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md bg-blue-600 px-2.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
          @click="openCreateFolder"
        >
          <FolderPlus class="h-3.5 w-3.5" />
          新建文件夹
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          @click="openCreateFile"
        >
          <FilePlus2 class="h-3.5 w-3.5" />
          新建文件
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          @click="handleImport(false)"
        >
          <Upload class="h-3.5 w-3.5" />
          导入文件
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          @click="handleImport(true)"
        >
          <FolderOpen class="h-3.5 w-3.5" />
          导入目录
        </button>

        <div class="mx-1 h-4 w-px bg-slate-200 dark:bg-slate-700" />

        <button
          type="button"
          :disabled="selectedPaths.size === 0"
          class="rounded-md border border-slate-200 bg-white p-1.5 text-slate-600 hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
          title="复制 (Ctrl+C)"
          @click="copySelected"
        >
          <Copy class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          :disabled="selectedPaths.size === 0"
          class="rounded-md border border-slate-200 bg-white p-1.5 text-slate-600 hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
          title="剪切 (Ctrl+X)"
          @click="cutSelected"
        >
          <Scissors class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          :disabled="!clipboard"
          class="rounded-md border border-slate-200 bg-white p-1.5 text-slate-600 hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
          title="粘贴 (Ctrl+V)"
          @click="pasteClipboard"
        >
          <ClipboardPaste class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          :disabled="selectedPaths.size === 0"
          class="rounded-md border border-slate-200 bg-white p-1.5 text-rose-500 hover:bg-rose-50 disabled:opacity-40 dark:border-slate-700 dark:bg-slate-800 dark:hover:bg-rose-950/50"
          title="移至回收站 (Del)"
          @click="trashSelected()"
        >
          <Trash2 class="h-3.5 w-3.5" />
        </button>
      </div>

      <div class="flex items-center gap-1.5">
        <div class="relative">
          <Search
            class="pointer-events-none absolute top-1/2 left-2 h-3 w-3 -translate-y-1/2 text-slate-400"
          />
          <input
            v-model="filterQuery"
            type="text"
            placeholder="过滤名称/备注/标签..."
            class="w-40 rounded-md border border-slate-200 bg-slate-50 py-1 pr-2 pl-6 text-xs text-slate-800 focus:border-blue-500 focus:bg-white focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:focus:bg-slate-800"
          />
        </div>

        <button
          type="button"
          :class="[
            'inline-flex items-center gap-1 rounded-md border px-2 py-1 text-[11px]',
            includeTemp
              ? 'border-blue-200 bg-blue-50 text-blue-700 dark:border-blue-900 dark:bg-blue-950/60 dark:text-blue-300'
              : 'border-slate-200 bg-white text-slate-500 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400',
          ]"
          title="切换显示 ~$* 临时锁文件与隐藏文件"
          @click="includeTemp = !includeTemp"
        >
          <Eye v-if="includeTemp" class="h-3 w-3" />
          <EyeOff v-else class="h-3 w-3" />
          临时文件
        </button>

        <div class="inline-flex rounded-md border border-slate-200 bg-white p-0.5 dark:border-slate-700 dark:bg-slate-800">
          <button
            type="button"
            :class="[
              'rounded p-1',
              viewMode === 'list' ? 'bg-slate-200 text-slate-900 dark:bg-slate-700 dark:text-slate-100' : 'text-slate-400',
            ]"
            @click="viewMode = 'list'"
          >
            <List class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            :class="[
              'rounded p-1',
              viewMode === 'grid' ? 'bg-slate-200 text-slate-900 dark:bg-slate-700 dark:text-slate-100' : 'text-slate-400',
            ]"
            @click="viewMode = 'grid'"
          >
            <LayoutGrid class="h-3.5 w-3.5" />
          </button>
        </div>

        <span
          class="rounded-full bg-emerald-50 px-2 py-0.5 text-[11px] font-medium text-emerald-700 dark:bg-emerald-950/50 dark:text-emerald-300"
        >
          {{ syncState === 'syncing' ? '刷新中' : '已同步' }}
        </span>

        <button
          type="button"
          class="rounded-md border border-slate-200 bg-white p-1.5 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
          title="刷新"
          @click="loadDir()"
        >
          <RefreshCw class="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          @click="api.revealInExplorer(currentAbsDir)"
        >
          <FolderOpen class="h-3.5 w-3.5" />
          打开系统目录
        </button>
      </div>
    </div>

    <!-- Breadcrumb bar -->
    <div
      class="flex h-9 shrink-0 items-center gap-1 border-b border-slate-200 bg-slate-50/80 px-4 text-xs dark:border-slate-800 dark:bg-slate-900/60"
    >
      <button
        type="button"
        :disabled="historyIndex <= 0"
        class="rounded p-1 text-slate-500 hover:bg-slate-200/70 disabled:opacity-30 dark:hover:bg-slate-800"
        @click="goBack"
      >
        <ArrowLeft class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        :disabled="historyIndex >= history.length - 1"
        class="rounded p-1 text-slate-500 hover:bg-slate-200/70 disabled:opacity-30 dark:hover:bg-slate-800"
        @click="goForward"
      >
        <ArrowRight class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        :disabled="!currentSubPath"
        class="rounded p-1 text-slate-500 hover:bg-slate-200/70 disabled:opacity-30 dark:hover:bg-slate-800"
        @click="goUp"
      >
        <ArrowUp class="h-3.5 w-3.5" />
      </button>

      <div class="mx-1 h-3.5 w-px bg-slate-200 dark:bg-slate-700" />

      <div class="flex min-w-0 items-center gap-0.5 overflow-x-auto">
        <template v-for="(item, idx) in breadcrumbs" :key="item.subPath">
          <ChevronRight v-if="idx > 0" class="h-3.5 w-3.5 shrink-0 text-slate-400" />
          <button
            type="button"
            class="shrink-0 rounded px-1.5 py-0.5 text-slate-600 hover:bg-slate-200/70 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
            @click="navigateTo(item.subPath)"
          >
            {{ item.label }}
          </button>
        </template>
      </div>
    </div>

    <!-- Main file area -->
    <div class="flex-1 overflow-y-auto p-3" @click.self="selectedPaths = new Set()">
      <div
        v-if="loading && displayedEntries.length === 0"
        class="py-16 text-center text-xs text-slate-400"
      >
        读取目录中...
      </div>

      <div
        v-else-if="displayedEntries.length === 0"
        class="flex h-full flex-col items-center justify-center rounded-xl border border-dashed border-slate-200 text-center dark:border-slate-800"
      >
        <Folder class="mb-2 h-8 w-8 text-slate-300 dark:text-slate-700" />
        <p class="text-xs font-medium text-slate-500">当前目录为空</p>
        <p class="mt-1 text-[11px] text-slate-400">
          可直接从 Windows 资源管理器拖入文件或文件夹
        </p>
      </div>

      <!-- List view -->
      <table v-else-if="viewMode === 'list'" class="w-full border-collapse text-left text-xs">
        <thead class="sticky top-0 z-10 bg-slate-50 text-[11px] font-medium text-slate-400 dark:bg-slate-950">
          <tr class="border-b border-slate-200 dark:border-slate-800">
            <th class="cursor-pointer px-3 py-2 hover:text-slate-600" @click="toggleSort('name')">
              名称 {{ sortBy === 'name' ? (sortAsc ? '↑' : '↓') : '' }}
            </th>
            <th class="min-w-[160px] px-3 py-2">
              备注 / 标签
            </th>
            <th class="w-20 cursor-pointer px-3 py-2 hover:text-slate-600" @click="toggleSort('type')">
              类型 {{ sortBy === 'type' ? (sortAsc ? '↑' : '↓') : '' }}
            </th>
            <th class="w-20 cursor-pointer px-3 py-2 hover:text-slate-600" @click="toggleSort('size')">
              大小 {{ sortBy === 'size' ? (sortAsc ? '↑' : '↓') : '' }}
            </th>
            <th class="w-32 cursor-pointer px-3 py-2 hover:text-slate-600" @click="toggleSort('modified')">
              修改时间 {{ sortBy === 'modified' ? (sortAsc ? '↑' : '↓') : '' }}
            </th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="entry in displayedEntries"
            :key="entry.path"
            :data-rel-path="entry.rel_path"
            draggable="true"
            :class="[
              'group cursor-pointer border-b border-slate-100 select-none dark:border-slate-800/60',
              selectedPaths.has(entry.path)
                ? 'bg-blue-50 text-blue-900 dark:bg-blue-950/60 dark:text-blue-200'
                : 'text-slate-700 hover:bg-slate-100/80 dark:text-slate-200 dark:hover:bg-slate-900',
            ]"
            @click="handleItemClick(entry, $event)"
            @dblclick="handleItemDblClick(entry)"
            @contextmenu.stop="showContextMenu($event, entry)"
            @dragstart="onRowDragStart($event, entry)"
            @dragend="onRowDragEnd"
            @dragover.prevent
            @drop="onFolderDrop($event, entry)"
          >
            <td class="px-3 py-2">
              <div class="flex items-center gap-2">
                <Folder
                  v-if="entry.is_dir"
                  class="h-4 w-4 shrink-0 text-amber-500"
                />
                <ImageIcon
                  v-else-if="isImageExtension(entry.extension)"
                  class="h-4 w-4 shrink-0 text-teal-500"
                />
                <FileText
                  v-else-if="entry.extension === 'md' || entry.extension === 'txt' || entry.extension === 'docx'"
                  class="h-4 w-4 shrink-0 text-blue-500"
                />
                <File v-else class="h-4 w-4 shrink-0 text-slate-400" />
                <span class="truncate">{{ entry.name }}</span>
              </div>
            </td>
            <td class="max-w-[260px] px-3 py-1.5">
              <button
                v-if="entry.tag || entry.note"
                type="button"
                class="flex max-w-full items-center gap-1.5 rounded px-1 py-0.5 text-left hover:bg-slate-200/60 dark:hover:bg-slate-800"
                :title="entry.note ?? entry.tag ?? ''"
                @click.stop="openNoteModal(entry)"
              >
                <span
                  v-if="entry.tag"
                  :class="['shrink-0 rounded-full border px-1.5 py-0 text-[10px] font-medium leading-4', getFileTagClass(entry.tag)]"
                >
                  {{ entry.tag }}
                </span>
                <span
                  v-if="entry.note"
                  class="truncate text-[11px] text-slate-500 dark:text-slate-400"
                >
                  {{ entry.note }}
                </span>
              </button>
              <button
                v-else
                type="button"
                class="inline-flex items-center gap-1 rounded px-1 py-0.5 text-[10px] text-slate-400 opacity-0 transition-opacity hover:bg-slate-200/60 hover:text-slate-600 group-hover:opacity-100 dark:hover:bg-slate-800"
                @click.stop="openNoteModal(entry)"
              >
                <StickyNote class="h-3 w-3" />
                添加备注
              </button>
            </td>
            <td class="px-3 py-2 text-[11px] text-slate-400">
              {{ entry.is_dir ? '文件夹' : entry.extension?.toUpperCase() || '文件' }}
            </td>
            <td class="px-3 py-2 text-[11px] text-slate-400">
              {{ entry.is_dir ? '-' : formatFileSize(entry.size) }}
            </td>
            <td class="px-3 py-2 text-[11px] text-slate-400">
              {{ entry.modified_at ?? '-' }}
            </td>
          </tr>
        </tbody>
      </table>

      <!-- Grid view -->
      <div v-else class="grid grid-cols-2 gap-2.5 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6">
        <div
          v-for="entry in displayedEntries"
          :key="entry.path"
          :data-rel-path="entry.rel_path"
          draggable="true"
          :class="[
            'relative flex cursor-pointer flex-col items-center rounded-xl border p-3 text-center select-none transition-colors',
            selectedPaths.has(entry.path)
              ? 'border-blue-400 bg-blue-50 dark:border-blue-700 dark:bg-blue-950/60'
              : 'border-slate-200 bg-white hover:border-slate-300 dark:border-slate-800 dark:bg-slate-900',
          ]"
          :title="entry.note ? `${entry.name}\n备注：${entry.note}` : entry.name"
          @click="handleItemClick(entry, $event)"
          @dblclick="handleItemDblClick(entry)"
          @contextmenu.stop="showContextMenu($event, entry)"
          @dragstart="onRowDragStart($event, entry)"
          @dragend="onRowDragEnd"
          @dragover.prevent
          @drop="onFolderDrop($event, entry)"
        >
          <span
            v-if="entry.tag"
            :class="['absolute top-1.5 right-1.5 max-w-[70px] truncate rounded-full border px-1.5 py-0 text-[9px] font-medium leading-4', getFileTagClass(entry.tag)]"
          >
            {{ entry.tag }}
          </span>
          <button
            v-if="entry.note"
            type="button"
            class="absolute top-1.5 left-1.5 rounded p-0.5 text-amber-500 hover:bg-amber-50 dark:hover:bg-amber-950/50"
            :title="entry.note"
            @click.stop="openNoteModal(entry)"
          >
            <StickyNote class="h-3.5 w-3.5" />
          </button>

          <Folder v-if="entry.is_dir" class="mb-2 h-9 w-9 text-amber-500" />
          <ImageIcon
            v-else-if="isImageExtension(entry.extension)"
            class="mb-2 h-9 w-9 text-teal-500"
          />
          <FileText
            v-else-if="entry.extension === 'md' || entry.extension === 'txt' || entry.extension === 'docx'"
            class="mb-2 h-9 w-9 text-blue-500"
          />
          <File v-else class="mb-2 h-9 w-9 text-slate-400" />
          <span class="line-clamp-2 w-full break-all text-[11px] text-slate-700 dark:text-slate-200">
            {{ entry.name }}
          </span>
        </div>
      </div>
    </div>

    <!-- Lightweight status & orphan-note cleanup bar -->
    <div
      v-if="orphanNotes.length > 0 || displayedEntries.length > 0"
      class="flex h-7 shrink-0 items-center justify-between border-t border-slate-200 bg-white/80 px-4 text-[11px] text-slate-400 dark:border-slate-800 dark:bg-slate-900/80"
    >
      <div>
        共 {{ displayedEntries.length }} 项
        <template v-if="selectedPaths.size > 0">
          · 已选 {{ selectedPaths.size }} 项
        </template>
      </div>
      <button
        v-if="orphanNotes.length > 0"
        type="button"
        class="inline-flex items-center gap-1 rounded-full border border-amber-200 bg-amber-50 px-2 py-0.5 text-[10px] font-medium text-amber-700 hover:bg-amber-100 dark:border-amber-800/80 dark:bg-amber-950/60 dark:text-amber-300 dark:hover:bg-amber-900/60"
        @click="showOrphanModal = true"
      >
        <AlertTriangle class="h-3 w-3" />
        {{ orphanNotes.length }} 条失效备注，点击清理
      </button>
    </div>

    <!-- Context menu -->
    <div
      v-if="ctxMenu"
      :style="{ left: `${ctxMenu.x}px`, top: `${ctxMenu.y}px` }"
      class="fixed z-50 min-w-44 rounded-lg border border-slate-200 bg-white py-1 text-xs shadow-lg dark:border-slate-700 dark:bg-slate-900"
      @click.stop
    >
      <template v-if="ctxMenu.entry">
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="handleItemDblClick(ctxMenu.entry); ctxMenu = null"
        >
          {{ !ctxMenu.entry.is_dir && isImageExtension(ctxMenu.entry.extension) ? '预览图片' : '打开' }}
        </button>
        <button
          v-if="!ctxMenu.entry.is_dir && isImageExtension(ctxMenu.entry.extension)"
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="openDefaultApp(ctxMenu.entry); ctxMenu = null"
        >
          用系统默认程序打开
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="openNoteModal(ctxMenu.entry); ctxMenu = null"
        >
          {{ ctxMenu.entry.note || ctxMenu.entry.tag ? '编辑备注 / 标签' : '添加备注 / 标签' }}
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="api.revealInExplorer(ctxMenu.entry.path); ctxMenu = null"
        >
          在资源管理器中定位
        </button>
        <template v-if="generalTools.length">
          <div class="my-1 border-t border-slate-100 dark:border-slate-800" />
          <div class="px-3 py-0.5 text-[10px] text-slate-400">使用已配置工具打开</div>
          <button
            v-for="tool in generalTools"
            :key="tool.id"
            type="button"
            class="flex w-full items-center gap-2 px-3 py-1 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
            @click="openWithTool(tool.id, ctxMenu.entry!.path)"
          >
            {{ tool.name }}
          </button>
        </template>
        <div class="my-1 border-t border-slate-100 dark:border-slate-800" />
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="copySelected(); ctxMenu = null"
        >
          复制
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="cutSelected(); ctxMenu = null"
        >
          剪切
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="duplicateSelected(ctxMenu.entry); ctxMenu = null"
        >
          创建副本
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="openRename(ctxMenu.entry); ctxMenu = null"
        >
          重命名 (F2)
        </button>
        <div class="my-1 border-t border-slate-100 dark:border-slate-800" />
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40"
          @click="trashSelected(ctxMenu.entry); ctxMenu = null"
        >
          移至回收站 (Del)
        </button>
      </template>
      <template v-else>
        <button
          v-if="isBatchModule"
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left font-medium text-emerald-700 hover:bg-emerald-50 dark:text-emerald-300 dark:hover:bg-emerald-950/40"
          @click="showDateBatchModal = true; ctxMenu = null"
        >
          新建日期批次目录
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="openCreateFolder(); ctxMenu = null"
        >
          新建文件夹
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="openCreateFile(); ctxMenu = null"
        >
          新建空白文件
        </button>
        <button
          v-if="clipboard"
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="pasteClipboard(); ctxMenu = null"
        >
          粘贴（{{ clipboard.paths.length }} 项）
        </button>
        <button
          type="button"
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="loadDir(); ctxMenu = null"
        >
          刷新
        </button>
      </template>
    </div>

    <!-- Prompt modal (create / rename) -->
    <div
      v-if="promptModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4"
      @click.self="promptModal = null"
    >
      <form
        class="w-full max-w-sm rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900"
        @submit.prevent="submitPrompt"
      >
        <h3 class="mb-3 text-sm font-semibold text-slate-900 dark:text-slate-100">
          {{ promptModal.title }}
        </h3>
        <input
          v-model="promptModal.value"
          type="text"
          autofocus
          :placeholder="promptModal.placeholder"
          class="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
        />
        <div class="mt-4 flex justify-end gap-2">
          <button
            type="button"
            class="rounded-md border border-slate-200 px-3 py-1.5 text-xs dark:border-slate-700"
            @click="promptModal = null"
          >
            取消
          </button>
          <button
            type="submit"
            class="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
          >
            确定
          </button>
        </div>
      </form>
    </div>

    <!-- Conflict dialog -->
    <div
      v-if="conflictDialog"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4"
      @click.self="conflictDialog = null"
    >
      <div class="w-full max-w-sm rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900">
        <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
          发现同名文件或文件夹
        </h3>
        <p class="mt-1.5 text-xs text-slate-500">
          目标目录已存在：{{ conflictDialog.names.slice(0, 3).join('、')
          }}{{ conflictDialog.names.length > 3 ? ` 等 ${conflictDialog.names.length} 项` : '' }}
        </p>
        <div class="mt-4 flex justify-end gap-2">
          <button
            type="button"
            class="rounded-md border border-slate-200 px-2.5 py-1.5 text-xs dark:border-slate-700"
            @click="resolveConflict('skip')"
          >
            跳过
          </button>
          <button
            type="button"
            class="rounded-md border border-amber-300 bg-amber-50 px-2.5 py-1.5 text-xs text-amber-800 hover:bg-amber-100 dark:border-amber-700 dark:bg-amber-950/60 dark:text-amber-200 dark:hover:bg-amber-900/60"
            @click="resolveConflict('overwrite')"
          >
            覆盖
          </button>
          <button
            type="button"
            class="rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
            @click="resolveConflict('rename')"
          >
            自动重命名
          </button>
        </div>
      </div>
    </div>

    <!-- P1 Modals -->
    <DateBatchModal
      :open="showDateBatchModal"
      :module-key="moduleKey"
      :existing-names="existingNames"
      @close="showDateBatchModal = false"
      @confirm="handleCreateDateBatch"
    />

    <FileNoteModal
      :open="!!noteModalEntry"
      :entry="noteModalEntry"
      @close="noteModalEntry = null"
      @save="handleSaveNote"
    />

    <OrphanNotesModal
      :open="showOrphanModal"
      :orphans="orphanNotes"
      :cleaning="cleaningOrphans"
      @close="showOrphanModal = false"
      @cleanup="handleCleanupOrphans"
    />

    <ImagePreviewModal
      :open="!!previewEntry"
      :entry="previewEntry"
      :images="previewImages"
      :suspend-shortcuts="!!noteModalEntry"
      @close="previewEntry = null"
      @select="(e) => (previewEntry = e)"
      @edit-note="(e) => openNoteModal(e)"
    />

    <ShapefilePromptModal
      :open="!!shapefilePrompt"
      :mode="shapefilePrompt?.mode ?? 'trash'"
      :main-name="shapefilePrompt?.mainName ?? ''"
      :new-main-name="shapefilePrompt?.newMainName"
      :companion-names="shapefilePrompt?.companionNames ?? []"
      @cancel="shapefilePrompt = null"
      @only-main="resolveShapefileAction(false)"
      @with-companions="resolveShapefileAction(true)"
    />
  </div>
</template>
