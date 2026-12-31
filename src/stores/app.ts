import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '@/lib/tauri'
import {
  MODULE_META,
  MODULE_ORDER,
  type CreateProjectPayload,
  type ExternalTool,
  type FileModuleKey,
  type ModuleKey,
  type Project,
  type ProjectModule,
  type ProjectStatus,
  type SettingsMap,
  type WorkspaceInfo,
} from '@/types'

const STORAGE_KEY_WORKSPACE = 'projecthub.workspace_root'

export const useAppStore = defineStore('app', () => {
  const workspace = ref<WorkspaceInfo | null>(null)
  const settings = ref<SettingsMap>({})
  const tools = ref<ExternalTool[]>([])
  const projects = ref<Project[]>([])

  const searchQuery = ref('')
  const statusFilter = ref<ProjectStatus | 'all'>('all')
  const activeProjectId = ref<string | null>(null)
  const activeModule = ref<ModuleKey>('code')
  const activePage = ref<'workspace' | 'settings'>('workspace')

  const showNewProjectModal = ref(false)
  const showProjectSettingsModal = ref(false)
  const showGlobalSearch = ref(false)

  const draggingFiles = ref<{
    projectId: string
    sourceModuleKey: FileModuleKey
    paths: string[]
  } | null>(null)
  const fileRefreshTick = ref(0)

  const pendingFileNav = ref<{
    moduleKey: FileModuleKey
    subPath: string
    selectRelPath?: string | null
  } | null>(null)

  const isLoading = ref(false)
  const toastMessage = ref<{ text: string; type: 'info' | 'success' | 'error' } | null>(null)
  let toastTimer: number | undefined

  function showToast(text: string, type: 'info' | 'success' | 'error' = 'info') {
    toastMessage.value = { text, type }
    if (toastTimer) window.clearTimeout(toastTimer)
    toastTimer = window.setTimeout(() => {
      toastMessage.value = null
    }, 3200)
  }

  let mediaBound = false

  function applyTheme(mode?: string) {
    const t = mode ?? settings.value.theme ?? 'system'
    const root = document.documentElement
    const media = window.matchMedia?.('(prefers-color-scheme: dark)')

    if (!mediaBound && media) {
      mediaBound = true
      media.addEventListener('change', () => {
        if ((settings.value.theme ?? 'system') === 'system') {
          root.classList.toggle('dark', media.matches)
        }
      })
    }

    if (t === 'dark') {
      root.classList.add('dark')
    } else if (t === 'light') {
      root.classList.remove('dark')
    } else {
      root.classList.toggle('dark', !!media?.matches)
    }
  }

  const activeProject = computed(
    () => projects.value.find((p) => p.id === activeProjectId.value) ?? null,
  )

  const enabledModules = computed<ModuleKey[]>(() => {
    const p = activeProject.value
    if (!p || !p.modules.length) return MODULE_ORDER
    return p.modules
      .filter((m) => m.enabled)
      .sort((a, b) => a.sort_order - b.sort_order)
      .map((m) => m.module_key)
  })

  const folderTemplates = computed<Record<string, string>>(() => {
    const defaults: Record<string, string> = {
      code: MODULE_META.code.defaultFolder!,
      reference: MODULE_META.reference.defaultFolder!,
      ui_design: MODULE_META.ui_design.defaultFolder!,
      feedback: MODULE_META.feedback.defaultFolder!,
      delivery: MODULE_META.delivery.defaultFolder!,
    }
    const raw = settings.value.module_folder_templates
    if (!raw) return defaults
    try {
      const parsed = JSON.parse(raw) as Record<string, string>
      return { ...defaults, ...parsed }
    } catch {
      return defaults
    }
  })

  const dropMode = computed<'copy' | 'move'>(() =>
    settings.value.drop_mode === 'move' ? 'move' : 'copy',
  )

  const showTempFiles = computed(() => settings.value.show_temp_files === 'true')

  const toolbarTools = computed(() =>
    tools.value.filter((t) => t.enabled && t.show_in_toolbar),
  )

  const filteredProjects = computed(() => {
    const q = searchQuery.value.trim().toLowerCase()
    return projects.value.filter((p) => {
      if (statusFilter.value !== 'all' && p.status !== statusFilter.value) {
        return false
      }
      if (!q) return true
      return (
        p.name.toLowerCase().includes(q) ||
        (p.description?.toLowerCase().includes(q) ?? false) ||
        (p.tags?.some((t) => t.toLowerCase().includes(q)) ?? false)
      )
    })
  })

  function ensureValidActiveModule() {
    const list = enabledModules.value
    if (list.length > 0 && !list.includes(activeModule.value)) {
      activeModule.value = list[0]
    }
  }

  async function initWorkspace(root: string) {
    isLoading.value = true
    try {
      workspace.value = await api.initWorkspace(root)
      localStorage.setItem(STORAGE_KEY_WORKSPACE, root)
      await Promise.all([refreshSettings(), refreshTools(), refreshProjects()])
      if (activeProjectId.value) {
        await api.watchProject(activeProjectId.value).catch(() => {})
      }
      activePage.value = 'workspace'
    } catch (err) {
      showToast(String(err), 'error')
      throw err
    } finally {
      isLoading.value = false
    }
  }

  async function restoreWorkspaceIfSaved() {
    const saved = localStorage.getItem(STORAGE_KEY_WORKSPACE)
    if (!saved) return
    try {
      await initWorkspace(saved)
    } catch {
      // User can re-select in Settings
    }
  }

  async function refreshSettings() {
    settings.value = await api.getSettings()
    applyTheme()
  }

  async function saveSettings(patch: SettingsMap) {
    settings.value = await api.updateSettings(patch)
    if (patch.theme !== undefined) applyTheme(patch.theme)
  }

  async function refreshTools() {
    tools.value = await api.listTools()
  }

  async function refreshProjects() {
    projects.value = await api.listProjects()
    if (
      activeProjectId.value &&
      !projects.value.some((p) => p.id === activeProjectId.value)
    ) {
      activeProjectId.value = projects.value[0]?.id ?? null
    }
    if (!activeProjectId.value && projects.value.length > 0) {
      activeProjectId.value = projects.value[0].id
    }
    ensureValidActiveModule()
  }

  async function createProject(payload: CreateProjectPayload) {
    const created = await api.createProject(payload)
    await refreshProjects()
    await selectProject(created.id)
    showToast(`已创建项目「${created.name}」`, 'success')
    return created
  }

  async function updateProject(id: string, patch: Partial<Project>) {
    const updated = await api.updateProject(id, patch)
    await refreshProjects()
    if (id === activeProjectId.value) {
      await api.watchProject(id).catch(() => {})
    }
    return updated
  }

  async function updateProjectModules(id: string, modules: ProjectModule[]) {
    await api.updateProjectModules(id, modules)
    await refreshProjects()
    ensureValidActiveModule()
  }

  async function deleteProject(id: string, deleteFiles: boolean) {
    await api.deleteProject(id, deleteFiles)
    if (activeProjectId.value === id) {
      activeProjectId.value = null
      await api.unwatchProject().catch(() => {})
    }
    await refreshProjects()
    showToast(deleteFiles ? '项目及目录已移至回收站' : '已移除项目登记', 'success')
  }

  async function selectProject(id: string) {
    activeProjectId.value = id
    activePage.value = 'workspace'
    ensureValidActiveModule()
    await api.watchProject(id).catch(() => {})
  }

  function openSettings() {
    activePage.value = 'settings'
  }

  function openWorkspace() {
    activePage.value = 'workspace'
  }

  async function jumpToLinkedFile(
    moduleKey: ModuleKey,
    relPath: string,
  ): Promise<boolean> {
    const project = activeProject.value
    if (!project) return false
    if (!MODULE_META[moduleKey]?.isFileModule) {
      showToast('不支持跳转到非资料模块', 'error')
      return false
    }
    const cleanRel = relPath.trim().replace(/\\/g, '/').replace(/^\/+|\/+$/g, '')
    if (!cleanRel) return false

    try {
      const check = await api.checkModuleEntry(project.id, moduleKey, cleanRel)
      if (!check.exists) {
        showToast('关联的文件或文件夹已不存在（可能已在外部移动或删除）', 'error')
        return false
      }
      if (!enabledModules.value.includes(moduleKey)) {
        showToast(
          `所属模块「${MODULE_META[moduleKey].label}」当前已关闭，请在项目设置中重新开启`,
          'info',
        )
        return false
      }
      const parentParts = cleanRel.split('/')
      parentParts.pop()
      pendingFileNav.value = {
        moduleKey: moduleKey as FileModuleKey,
        subPath: check.is_dir ? cleanRel : parentParts.join('/'),
        selectRelPath: check.is_dir ? null : cleanRel,
      }
      activePage.value = 'workspace'
      activeModule.value = moduleKey
      return true
    } catch (err) {
      showToast(String(err), 'error')
      return false
    }
  }

  return {
    workspace,
    settings,
    tools,
    projects,
    searchQuery,
    statusFilter,
    activeProjectId,
    activeModule,
    activePage,
    showNewProjectModal,
    showProjectSettingsModal,
    showGlobalSearch,
    draggingFiles,
    fileRefreshTick,
    pendingFileNav,
    isLoading,
    toastMessage,
    activeProject,
    enabledModules,
    folderTemplates,
    dropMode,
    showTempFiles,
    toolbarTools,
    filteredProjects,
    showToast,
    applyTheme,
    initWorkspace,
    restoreWorkspaceIfSaved,
    refreshSettings,
    saveSettings,
    refreshTools,
    refreshProjects,
    createProject,
    updateProject,
    updateProjectModules,
    deleteProject,
    selectProject,
    openSettings,
    openWorkspace,
    jumpToLinkedFile,
  }
})
