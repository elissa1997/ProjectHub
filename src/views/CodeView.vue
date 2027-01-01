<script setup lang="ts">
import {
  ArrowDownToLine,
  ArrowUpFromLine,
  ChevronDown,
  ChevronRight,
  Cloud,
  CloudOff,
  ExternalLink,
  FolderGit2,
  FolderOpen,
  FolderRoot,
  FolderTree,
  GitBranch,
  GitCommitHorizontal,
  History,
  Link2,
  RefreshCw,
  ScanSearch,
  Shield,
  UploadCloud,
  X,
} from 'lucide-vue-next'
import { computed, onMounted, reactive, ref, watch } from 'vue'
import InitVcsModal from '@/components/code/InitVcsModal.vue'
import { Select } from '@/components/ui/select'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import type { CodeRepo, CodeScanMode, RepoStatus, VcsCommit } from '@/types'

const store = useAppStore()

const repos = ref<CodeRepo[]>([])
const scanning = ref(false)
const switchingMode = ref(false)

const codeFolder = computed(
  () =>
    store.activeProject?.modules.find((m) => m.module_key === 'code')
      ?.folder_name || '01_code',
)
const isShowingCodeRoot = computed(
  () =>
    repos.value.length === 1 && repos.value[0].rel_path === codeFolder.value,
)
const isCodeRootVcs = computed(
  () => isShowingCodeRoot.value && repos.value[0].vcs_type !== 'none',
)
const statusMap = reactive<Record<string, RepoStatus | null>>({})
const logMap = reactive<Record<string, VcsCommit[]>>({})
const errorMap = reactive<Record<string, string | null>>({})
const expandedIds = reactive<Record<string, boolean>>({})
const updatingMap = reactive<Record<string, boolean>>({})
const pushingMap = reactive<Record<string, boolean>>({})
const switchingVcsMap = reactive<Record<string, boolean>>({})

function isDualVcs(repo: CodeRepo): boolean {
  return !!repo.has_git && !!repo.has_svn
}

async function switchActiveVcs(repo: CodeRepo, target: 'git' | 'svn') {
  if (repo.vcs_type === target || switchingVcsMap[repo.id]) return
  switchingVcsMap[repo.id] = true
  try {
    const updated = await api.setRepoActiveVcs(repo.id, target)
    repo.vcs_type = updated.vcs_type
    repo.has_git = updated.has_git
    repo.has_svn = updated.has_svn
    statusMap[repo.id] = null
    logMap[repo.id] = []
    errorMap[repo.id] = null
    await refreshRepo(repo)
    store.showToast(
      `${repo.name}：已切换为 ${target.toUpperCase()} 管理`,
      'success',
    )
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    switchingVcsMap[repo.id] = false
  }
}

const commitModal = ref<{
  repo: CodeRepo
  message: string
  submitting: boolean
  error: string
} | null>(null)

const initModal = ref<{
  repo: CodeRepo
  tab: 'git' | 'svn'
} | null>(null)

const remoteModal = ref<{
  repo: CodeRepo
  name: string
  url: string
  hasExisting: boolean
  submitting: boolean
  error: string
} | null>(null)

function openInitModal(repo: CodeRepo, tab: 'git' | 'svn' = 'git') {
  initModal.value = { repo, tab }
}

async function onInitDone(message: string) {
  initModal.value = null
  store.showToast(message, 'success')
  await scanAndLoad()
}

function openRemoteModal(repo: CodeRepo) {
  const st = statusMap[repo.id]
  remoteModal.value = {
    repo,
    name: st?.remote_name || 'origin',
    url: st?.remote_url || '',
    hasExisting: !!st?.has_remote,
    submitting: false,
    error: '',
  }
}

async function submitRemote(remove = false) {
  const modal = remoteModal.value
  if (!modal) return
  if (!remove && !modal.url.trim()) {
    modal.error = '请输入远端仓库地址'
    return
  }
  modal.submitting = true
  modal.error = ''
  try {
    const msg = await api.vcsSetRemote(
      modal.repo.id,
      modal.name.trim() || 'origin',
      remove ? '' : modal.url.trim(),
    )
    store.showToast(`${modal.repo.name}：${msg}`, 'success')
    remoteModal.value = null
    await refreshRepo(modal.repo)
  } catch (err) {
    modal.error = String(err)
  } finally {
    if (remoteModal.value) remoteModal.value.submitting = false
  }
}

async function handleVcsUpdate(repo: CodeRepo) {
  updatingMap[repo.id] = true
  try {
    const out = await api.vcsUpdateRepo(repo.id)
    const firstLine = out.split(/\r?\n/)[0]?.trim() || '已更新'
    store.showToast(`${repo.name}：${firstLine}`, 'success')
    await refreshRepo(repo)
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    updatingMap[repo.id] = false
  }
}

async function handleVcsPush(repo: CodeRepo) {
  const st = statusMap[repo.id]
  if (repo.vcs_type === 'git' && !st?.has_remote) {
    openRemoteModal(repo)
    return
  }
  pushingMap[repo.id] = true
  try {
    const out = await api.vcsPushRepo(repo.id)
    const firstLine = out.split(/\r?\n/)[0]?.trim() || '推送成功'
    store.showToast(`${repo.name}：${firstLine}`, 'success')
    await refreshRepo(repo)
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    pushingMap[repo.id] = false
  }
}

function openCommitModal(repo: CodeRepo) {
  const st = statusMap[repo.id]
  if (st && st.clean) {
    store.showToast('当前工作区没有可提交的改动', 'info')
    return
  }
  commitModal.value = {
    repo,
    message: '',
    submitting: false,
    error: '',
  }
}

async function submitCommit() {
  const modal = commitModal.value
  if (!modal) return
  const msg = modal.message.trim()
  if (!msg) {
    modal.error = '请输入提交说明'
    return
  }
  modal.submitting = true
  modal.error = ''
  try {
    const out = await api.vcsCommitRepo(modal.repo.id, msg)
    const firstLine = out.split(/\r?\n/)[0]?.trim() || '提交成功'
    store.showToast(`${modal.repo.name}：${firstLine}`, 'success')
    commitModal.value = null
    await refreshRepo(modal.repo)
  } catch (err) {
    modal.error = String(err)
  } finally {
    if (commitModal.value) {
      commitModal.value.submitting = false
    }
  }
}

function onCommitKeydown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
    e.preventDefault()
    void submitCommit()
  }
}

const editorTools = computed(() =>
  store.tools.filter((t) => t.enabled && t.kind === 'editor'),
)
const preferredEditorOptions = computed(() => [
  { value: '', label: '默认编辑器' },
  ...editorTools.value.map((t) => ({ value: t.id, label: t.name })),
])
const vcsGuiTools = computed(() =>
  store.tools.filter((t) => t.enabled && t.kind === 'vcs_gui'),
)

function repoAbsPath(repo: CodeRepo): string {
  const root = store.workspace?.root ?? ''
  const dir = store.activeProject?.dir_name ?? ''
  return `${root}\\${dir}\\${repo.rel_path.replace(/\//g, '\\')}`
}

async function toggleCodeScanMode() {
  const p = store.activeProject
  if (!p) return
  const nextMode: CodeScanMode = isShowingCodeRoot.value ? 'multi' : 'root'
  switchingMode.value = true
  try {
    repos.value = await api.setCodeScanMode(p.id, nextMode)
    p.code_scan_mode = nextMode
    for (const r of repos.value) {
      if (expandedIds[r.id] === undefined) expandedIds[r.id] = true
    }
    await refreshAllStatuses()
    store.showToast(
      nextMode === 'root'
        ? `已将 ${codeFolder.value} 作为单仓库根目录`
        : `已切换为扫描 ${codeFolder.value} 下子目录`,
      'success',
    )
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    switchingMode.value = false
  }
}

async function scanAndLoad() {
  const p = store.activeProject
  if (!p) return
  scanning.value = true
  try {
    repos.value = await api.scanRepos(p.id)
    for (const r of repos.value) {
      if (expandedIds[r.id] === undefined) expandedIds[r.id] = true
    }
    await refreshAllStatuses()
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    scanning.value = false
  }
}

async function refreshRepo(repo: CodeRepo) {
  errorMap[repo.id] = null
  try {
    const [st, logs] = await Promise.all([
      api.getRepoStatus(repo.id),
      api.getRepoLog(repo.id, 30),
    ])
    statusMap[repo.id] = st
    logMap[repo.id] = logs
  } catch (err) {
    errorMap[repo.id] = String(err)
  }
}

async function refreshAllStatuses() {
  await Promise.all(
    repos.value.filter((r) => r.vcs_type !== 'none').map((r) => refreshRepo(r)),
  )
}

async function launchToolForRepo(toolId: string, repo: CodeRepo) {
  try {
    await api.launchTool(toolId, repoAbsPath(repo))
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function changePreferredTool(repo: CodeRepo, toolId: string) {
  const next = toolId || null
  await api.setRepoPreferredTool(repo.id, next)
  repo.preferred_tool_id = next
  store.showToast('已更新该仓库默认编辑器', 'success')
}

function sortedEditorButtons(repo: CodeRepo) {
  const list = [...editorTools.value].filter(
    (t) => t.show_in_toolbar || t.id === repo.preferred_tool_id,
  )
  return list.sort((a, b) => {
    if (a.id === repo.preferred_tool_id) return -1
    if (b.id === repo.preferred_tool_id) return 1
    return a.sort_order - b.sort_order
  })
}

const changeBadgeClass: Record<string, string> = {
  M: 'bg-amber-100 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300',
  A: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950/60 dark:text-emerald-300',
  D: 'bg-rose-100 text-rose-800 dark:bg-rose-950/60 dark:text-rose-300',
  '?': 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300',
}

watch(
  () => store.activeProjectId,
  () => {
    void scanAndLoad()
  },
)

onMounted(() => {
  void scanAndLoad()
})
</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto bg-slate-50 p-5 dark:bg-slate-950">
    <!-- Top bar -->
    <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-2">
        <GitBranch class="h-4 w-4 text-slate-500 dark:text-slate-400" />
        <h2 class="text-sm font-semibold text-slate-800 dark:text-slate-100">
          代码目录与仓库（{{ repos.length }}）
        </h2>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          v-if="store.toolbarTools.length === 0"
          type="button"
          class="rounded-md border border-dashed border-slate-300 px-2.5 py-1.5 text-[11px] text-slate-500 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-400 dark:hover:bg-slate-800"
          @click="store.openSettings()"
        >
          + 前往全局设置配置编辑器
        </button>
        <button
          v-if="!isCodeRootVcs"
          type="button"
          :disabled="switchingMode || scanning"
          class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          :title="
            isShowingCodeRoot
              ? `改为扫描 ${codeFolder} 下的子目录/多仓库`
              : `直接将 ${codeFolder} 目录本身作为单个仓库根目录管理`
          "
          @click="toggleCodeScanMode"
        >
          <FolderTree v-if="isShowingCodeRoot" class="h-3.5 w-3.5" />
          <FolderRoot v-else class="h-3.5 w-3.5" />
          {{ isShowingCodeRoot ? '扫描子目录' : `以 ${codeFolder} 为单仓库` }}
        </button>
        <button
          type="button"
          :disabled="scanning"
          class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          @click="scanAndLoad"
        >
          <ScanSearch class="h-3.5 w-3.5" />
          {{ scanning ? '扫描中...' : '重新扫描仓库' }}
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          @click="refreshAllStatuses"
        >
          <RefreshCw class="h-3.5 w-3.5" />
          刷新状态
        </button>
      </div>
    </div>

    <!-- Empty state -->
    <div
      v-if="repos.length === 0"
      class="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-slate-200 bg-white/70 p-10 text-center dark:border-slate-800 dark:bg-slate-900/50"
    >
      <GitBranch class="mb-2 h-8 w-8 text-slate-300 dark:text-slate-700" />
      <p class="text-sm font-medium text-slate-700 dark:text-slate-200">
        暂未检测到代码目录或仓库
      </p>
      <p class="mt-1 max-w-md text-xs text-slate-400">
        将代码文件夹或 Git / SVN 仓库放到本项目的 {{ codeFolder }} 目录下，然后点击「重新扫描仓库」，或直接将 {{ codeFolder }} 作为单仓库根目录使用。
      </p>
      <button
        type="button"
        :disabled="switchingMode"
        class="mt-4 inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
        @click="toggleCodeScanMode"
      >
        <FolderRoot class="h-3.5 w-3.5" />
        以 {{ codeFolder }} 为单仓库
      </button>
    </div>

    <!-- Repo cards -->
    <div v-else class="space-y-4">
      <div
        v-for="repo in repos"
        :key="repo.id"
        class="overflow-hidden rounded-xl border border-slate-200 bg-white dark:border-slate-800 dark:bg-slate-900"
      >
        <!-- Row 1: Repo identity + Editor open actions -->
        <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <button
            type="button"
            class="flex min-w-0 flex-wrap items-center gap-2 text-left"
            @click="expandedIds[repo.id] = !expandedIds[repo.id]"
          >
            <ChevronDown
              v-if="expandedIds[repo.id]"
              class="h-4 w-4 shrink-0 text-slate-400"
            />
            <ChevronRight v-else class="h-4 w-4 shrink-0 text-slate-400" />
            <span class="truncate text-sm font-semibold text-slate-900 dark:text-slate-100">
              {{ repo.name }}
            </span>
            <span
              v-if="repo.rel_path === codeFolder"
              class="rounded bg-blue-50 px-1.5 py-0.5 text-[10px] font-medium text-blue-700 dark:bg-blue-950/60 dark:text-blue-300"
            >
              根目录
            </span>
            <div
              v-if="isDualVcs(repo)"
              class="inline-flex items-center overflow-hidden rounded-full border border-slate-200 bg-slate-100 p-0.5 dark:border-slate-700 dark:bg-slate-800"
              role="group"
              aria-label="切换版本控制工具"
              @click.stop
            >
              <button
                type="button"
                :disabled="switchingVcsMap[repo.id]"
                :class="[
                  'rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase transition-colors disabled:opacity-50',
                  repo.vcs_type === 'git'
                    ? 'bg-orange-500 text-white shadow-xs dark:bg-orange-600'
                    : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200',
                ]"
                title="切换为 Git 视图与操作"
                @click="switchActiveVcs(repo, 'git')"
              >
                GIT
              </button>
              <button
                type="button"
                :disabled="switchingVcsMap[repo.id]"
                :class="[
                  'rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase transition-colors disabled:opacity-50',
                  repo.vcs_type === 'svn'
                    ? 'bg-sky-500 text-white shadow-xs dark:bg-sky-600'
                    : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200',
                ]"
                title="切换为 SVN 视图与操作"
                @click="switchActiveVcs(repo, 'svn')"
              >
                SVN
              </button>
            </div>
            <span
              v-else
              :class="[
                'rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase',
                repo.vcs_type === 'git'
                  ? 'bg-orange-50 text-orange-700 dark:bg-orange-950/60 dark:text-orange-300'
                  : repo.vcs_type === 'svn'
                    ? 'bg-sky-50 text-sky-700 dark:bg-sky-950/60 dark:text-sky-300'
                    : 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300',
              ]"
            >
              {{ repo.vcs_type === 'none' ? '普通目录' : repo.vcs_type }}
            </span>
            <span
              v-if="isDualVcs(repo)"
              class="rounded-full bg-amber-50 px-1.5 py-0.5 text-[10px] font-medium text-amber-700 dark:bg-amber-950/60 dark:text-amber-300"
              title="检测到该目录同时包含 .git 和 .svn，可点击左侧开关切换当前管理的 VCS。请确保已在 .gitignore 中忽略 .svn/，并在 svn:ignore 中忽略 .git。"
            >
              双 VCS
            </span>
            <span
              v-if="repo.vcs_type === 'none'"
              class="rounded-full bg-slate-100 px-2 py-0.5 text-[11px] text-slate-500 dark:bg-slate-800 dark:text-slate-400"
            >
              未托管
            </span>
            <template v-else-if="statusMap[repo.id]">
              <span
                class="max-w-[200px] truncate rounded bg-slate-100 px-1.5 py-0.5 text-[11px] text-slate-600 dark:bg-slate-800 dark:text-slate-300"
                :title="statusMap[repo.id]!.branch_or_url"
              >
                {{ statusMap[repo.id]!.branch_or_url }}
              </span>
              <span
                :class="[
                  'rounded-full px-2 py-0.5 text-[11px] font-medium',
                  statusMap[repo.id]!.clean
                    ? 'bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300'
                    : 'bg-amber-50 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300',
                ]"
              >
                {{
                  statusMap[repo.id]!.clean
                    ? '工作区干净'
                    : `${statusMap[repo.id]!.changes.length} 项变动`
                }}
              </span>
              <span
                v-if="repo.vcs_type === 'git'"
                :class="[
                  'inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium',
                  statusMap[repo.id]!.has_remote
                    ? 'bg-sky-50 text-sky-700 dark:bg-sky-950/60 dark:text-sky-300'
                    : 'bg-amber-50 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300',
                ]"
                :title="statusMap[repo.id]!.remote_url || '尚未配置 Git 远端仓库'"
              >
                <Cloud v-if="statusMap[repo.id]!.has_remote" class="h-3 w-3" />
                <CloudOff v-else class="h-3 w-3" />
                {{
                  statusMap[repo.id]!.has_remote
                    ? statusMap[repo.id]!.remote_name || '已连远端'
                    : '未配置远端'
                }}
              </span>
            </template>
          </button>

          <!-- Editor / Open group -->
          <div class="flex flex-wrap items-center gap-1.5">
            <button
              v-for="tool in sortedEditorButtons(repo)"
              :key="tool.id"
              type="button"
              :class="[
                'inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-xs font-medium transition-colors',
                tool.id === repo.preferred_tool_id
                  ? 'bg-blue-600 text-white hover:bg-blue-700'
                  : 'border border-slate-200 bg-white text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700',
              ]"
              :title="
                tool.run_as_admin
                  ? `以管理员身份启动 ${tool.name}（ProjectHub 保持普通权限，不影响文件拖入）`
                  : `使用 ${tool.name} 打开`
              "
              @click="launchToolForRepo(tool.id, repo)"
            >
              <ExternalLink class="h-3 w-3" />
              {{ tool.name }}
              <Shield
                v-if="tool.run_as_admin"
                class="h-3 w-3 text-amber-500 dark:text-amber-400"
              />
            </button>

            <button
              type="button"
              class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
              title="在资源管理器中打开"
              @click="api.revealInExplorer(repoAbsPath(repo))"
            >
              <FolderOpen class="h-3.5 w-3.5" />
            </button>

            <Select
              v-if="editorTools.length > 0"
              :model-value="repo.preferred_tool_id ?? ''"
              :options="preferredEditorOptions"
              class="h-7 w-28 text-[11px]"
              title="为该仓库指定默认编辑器"
              @update:model-value="(v) => changePreferredTool(repo, v)"
            />
          </div>
        </div>

        <!-- Row 2: Dedicated VCS action bar -->
        <div
          class="flex flex-wrap items-center justify-between gap-2 border-t border-slate-100 bg-slate-50/60 px-4 py-2 dark:border-slate-800/80 dark:bg-slate-950/35"
        >
          <!-- Left: remote info or plain dir hint -->
          <div class="flex min-w-0 items-center gap-2 text-[11px] text-slate-500 dark:text-slate-400">
            <template v-if="repo.vcs_type === 'none'">
              <FolderGit2 class="h-3.5 w-3.5 shrink-0 text-slate-400" />
              <span class="truncate">尚未启用版本控制，可直接初始化 Git 或上传到 SVN</span>
            </template>
            <template v-else-if="repo.vcs_type === 'git'">
              <button
                type="button"
                class="inline-flex min-w-0 items-center gap-1.5 rounded px-1.5 py-0.5 transition-colors hover:bg-slate-200/70 dark:hover:bg-slate-800"
                :title="
                  statusMap[repo.id]?.remote_url
                    ? `点击修改远端地址：${statusMap[repo.id]!.remote_url}`
                    : '点击绑定 Git 远端仓库'
                "
                @click="openRemoteModal(repo)"
              >
                <Link2 class="h-3 w-3 shrink-0" />
                <span
                  v-if="statusMap[repo.id]?.remote_url"
                  class="max-w-[340px] truncate font-mono text-slate-600 dark:text-slate-300"
                >
                  {{ statusMap[repo.id]!.remote_name || 'origin' }}: {{ statusMap[repo.id]!.remote_url }}
                </span>
                <span v-else class="text-amber-600 dark:text-amber-400">
                  未配置远端仓库 · 点击绑定
                </span>
              </button>
            </template>
            <template v-else>
              <Link2 class="h-3 w-3 shrink-0 text-sky-500" />
              <span
                class="max-w-[360px] truncate font-mono text-slate-600 dark:text-slate-300"
                :title="statusMap[repo.id]?.branch_or_url"
              >
                {{ statusMap[repo.id]?.branch_or_url || 'SVN 工作副本' }}
              </span>
            </template>
          </div>

          <!-- Right: VCS buttons + VCS GUI tools -->
          <div class="flex flex-wrap items-center gap-1.5">
            <template v-if="repo.vcs_type === 'none'">
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded-md border border-orange-200 bg-orange-50 px-2.5 py-1 text-xs font-medium text-orange-700 hover:bg-orange-100 dark:border-orange-800/70 dark:bg-orange-950/50 dark:text-orange-300 dark:hover:bg-orange-900/60"
                @click="openInitModal(repo, 'git')"
              >
                <GitBranch class="h-3.5 w-3.5" />
                初始化 Git
              </button>
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded-md border border-sky-200 bg-sky-50 px-2.5 py-1 text-xs font-medium text-sky-700 hover:bg-sky-100 dark:border-sky-800/70 dark:bg-sky-950/50 dark:text-sky-300 dark:hover:bg-sky-900/60"
                @click="openInitModal(repo, 'svn')"
              >
                <UploadCloud class="h-3.5 w-3.5" />
                上传 / 关联 SVN
              </button>
            </template>

            <template v-else>
              <button
                type="button"
                :disabled="updatingMap[repo.id]"
                class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1 text-xs text-slate-700 hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
                :title="repo.vcs_type === 'git' ? '执行 git pull' : '执行 svn update'"
                @click="handleVcsUpdate(repo)"
              >
                <ArrowDownToLine class="h-3.5 w-3.5" />
                {{
                  updatingMap[repo.id]
                    ? '更新中...'
                    : repo.vcs_type === 'git'
                      ? '拉取'
                      : '更新'
                }}
              </button>
              <button
                v-if="repo.vcs_type === 'git'"
                type="button"
                :disabled="pushingMap[repo.id]"
                class="inline-flex items-center gap-1 rounded-md border border-sky-200 bg-sky-50 px-2 py-1 text-xs font-medium text-sky-700 hover:bg-sky-100 disabled:opacity-50 dark:border-sky-800/70 dark:bg-sky-950/50 dark:text-sky-300 dark:hover:bg-sky-900/60"
                :title="
                  statusMap[repo.id]?.has_remote
                    ? '执行 git push（首次自动建立上游跟踪）'
                    : '尚未配置远端仓库，点击先绑定远端'
                "
                @click="handleVcsPush(repo)"
              >
                <ArrowUpFromLine class="h-3.5 w-3.5" />
                {{ pushingMap[repo.id] ? '推送中...' : '推送' }}
              </button>
              <button
                type="button"
                :disabled="statusMap[repo.id]?.clean"
                class="inline-flex items-center gap-1 rounded-md border border-emerald-200 bg-emerald-50 px-2 py-1 text-xs font-medium text-emerald-700 hover:bg-emerald-100 disabled:opacity-45 dark:border-emerald-800/70 dark:bg-emerald-950/60 dark:text-emerald-300 dark:hover:bg-emerald-900/60"
                :title="
                  repo.vcs_type === 'git'
                    ? '暂存并提交全部改动 (git add -A && git commit)'
                    : '提交已受控改动 (svn commit)'
                "
                @click="openCommitModal(repo)"
              >
                <GitCommitHorizontal class="h-3.5 w-3.5" />
                提交
              </button>
            </template>

            <div
              v-if="vcsGuiTools.length > 0 && repo.vcs_type !== 'none'"
              class="mx-0.5 h-3.5 w-px bg-slate-200 dark:bg-slate-700"
            />
            <button
              v-for="gtool in repo.vcs_type !== 'none' ? vcsGuiTools : []"
              :key="gtool.id"
              type="button"
              class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1 text-[11px] text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
              :title="gtool.run_as_admin ? `以管理员身份启动 ${gtool.name}` : gtool.name"
              @click="launchToolForRepo(gtool.id, repo)"
            >
              {{ gtool.name }}
              <Shield
                v-if="gtool.run_as_admin"
                class="h-2.5 w-2.5 text-amber-500 dark:text-amber-400"
              />
            </button>
          </div>
        </div>

        <!-- Expanded body (for Git / SVN status & log) -->
        <div
          v-if="expandedIds[repo.id] && repo.vcs_type !== 'none'"
          class="border-t border-slate-100 bg-slate-50/40 p-4 dark:border-slate-800 dark:bg-slate-950/40"
        >
          <p v-if="errorMap[repo.id]" class="text-xs text-rose-600 dark:text-rose-400">
            {{ errorMap[repo.id] }}
          </p>

          <div v-else class="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <!-- Changes -->
            <div>
              <div class="mb-2 text-xs font-semibold text-slate-700 dark:text-slate-300">
                变更文件（{{ statusMap[repo.id]?.changes.length ?? 0 }}）
              </div>
              <div
                v-if="!statusMap[repo.id]?.changes.length"
                class="rounded-lg border border-dashed border-slate-200 py-5 text-center text-xs text-slate-400 dark:border-slate-800"
              >
                无未提交改动
              </div>
              <div
                v-else
                class="max-h-56 divide-y divide-slate-100 overflow-y-auto rounded-lg border border-slate-200 bg-white dark:divide-slate-800 dark:border-slate-800 dark:bg-slate-900"
              >
                <div
                  v-for="ch in statusMap[repo.id]!.changes"
                  :key="ch.path"
                  class="flex items-center gap-2 px-3 py-1.5 text-xs"
                >
                  <span
                    :class="[
                      'w-5 shrink-0 rounded text-center text-[10px] font-bold',
                      changeBadgeClass[ch.status] ?? changeBadgeClass.M,
                    ]"
                  >
                    {{ ch.status }}
                  </span>
                  <span class="truncate text-slate-700 dark:text-slate-200">{{
                    ch.path
                  }}</span>
                </div>
              </div>
            </div>

            <!-- Logs -->
            <div>
              <div class="mb-2 flex items-center gap-1.5 text-xs font-semibold text-slate-700 dark:text-slate-300">
                <History class="h-3.5 w-3.5" />
                最近提交记录（{{ logMap[repo.id]?.length ?? 0 }}）
              </div>
              <div
                v-if="!logMap[repo.id]?.length"
                class="rounded-lg border border-dashed border-slate-200 py-5 text-center text-xs text-slate-400 dark:border-slate-800"
              >
                暂无提交记录
              </div>
              <div
                v-else
                class="max-h-56 divide-y divide-slate-100 overflow-y-auto rounded-lg border border-slate-200 bg-white dark:divide-slate-800 dark:border-slate-800 dark:bg-slate-900"
              >
                <div
                  v-for="c in logMap[repo.id]"
                  :key="c.hash"
                  class="flex items-start justify-between gap-2 px-3 py-1.5 text-xs"
                >
                  <div class="min-w-0 flex-1">
                    <div class="truncate text-slate-800 dark:text-slate-100">
                      {{ c.message }}
                    </div>
                    <div class="text-[10px] text-slate-400">
                      {{ c.short_hash }} · {{ c.author }}
                    </div>
                  </div>
                  <span class="shrink-0 text-[10px] text-slate-400">{{
                    c.date
                  }}</span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Simple commit modal -->
    <div
      v-if="commitModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
      @click.self="!commitModal.submitting && (commitModal = null)"
    >
      <form
        class="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900"
        @submit.prevent="submitCommit"
      >
        <div class="mb-3 flex items-start justify-between gap-3">
          <div class="flex items-center gap-2">
            <div
              class="flex h-8 w-8 items-center justify-center rounded-lg bg-emerald-50 text-emerald-600 dark:bg-emerald-950/70 dark:text-emerald-300"
            >
              <GitCommitHorizontal class="h-4 w-4" />
            </div>
            <div>
              <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
                提交改动 · {{ commitModal.repo.name }}
              </h3>
              <p class="text-[11px] text-slate-400">
                {{
                  commitModal.repo.vcs_type === 'git'
                    ? isDualVcs(commitModal.repo)
                      ? '将自动暂存改动（已自动排除 .svn/）并创建本地提交'
                      : '将自动暂存全部改动 (git add -A) 并创建本地提交'
                    : '将执行 svn commit（未受控 ? 文件需先手动 add）'
                }}
              </p>
            </div>
          </div>
          <button
            type="button"
            :disabled="commitModal.submitting"
            class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 disabled:opacity-40 dark:hover:bg-slate-800 dark:hover:text-slate-200"
            @click="commitModal = null"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div
          v-if="isDualVcs(commitModal.repo)"
          class="mb-3 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-[11px] text-amber-800 dark:border-amber-800/60 dark:bg-amber-950/40 dark:text-amber-300"
        >
          检测到该目录同时包含 <span class="font-mono">.git</span> 与
          <span class="font-mono">.svn</span>，本次仅提交到
          <span class="font-semibold uppercase">{{ commitModal.repo.vcs_type }}</span>。请确保两套工具已互加忽略规则。
        </div>

        <div
          v-if="statusMap[commitModal.repo.id]?.changes.length"
          class="mb-3 max-h-32 overflow-y-auto rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-2 text-[11px] dark:border-slate-700 dark:bg-slate-800/60"
        >
          <div
            v-for="ch in statusMap[commitModal.repo.id]!.changes"
            :key="ch.path"
            class="flex items-center gap-2 py-0.5"
          >
            <span
              :class="[
                'w-4 shrink-0 rounded text-center text-[9px] font-bold',
                changeBadgeClass[ch.status] ?? changeBadgeClass.M,
              ]"
            >
              {{ ch.status }}
            </span>
            <span class="truncate font-mono text-slate-600 dark:text-slate-300">
              {{ ch.path }}
            </span>
          </div>
        </div>

        <textarea
          v-model="commitModal.message"
          rows="3"
          autofocus
          placeholder="请输入提交说明（如：feat: 完成数据导出功能）..."
          class="w-full resize-none rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
          @keydown="onCommitKeydown"
        />

        <p v-if="commitModal.error" class="mt-2 text-[11px] text-rose-600 dark:text-rose-400">
          {{ commitModal.error }}
        </p>

        <div class="mt-4 flex items-center justify-between">
          <span class="text-[10px] text-slate-400">Ctrl + Enter 快速提交</span>
          <div class="flex gap-2">
            <button
              type="button"
              :disabled="commitModal.submitting"
              class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
              @click="commitModal = null"
            >
              取消
            </button>
            <button
              type="submit"
              :disabled="commitModal.submitting"
              class="rounded-md bg-emerald-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-emerald-700 disabled:opacity-50"
            >
              {{ commitModal.submitting ? '提交中...' : '确认提交' }}
            </button>
          </div>
        </div>
      </form>
    </div>

    <!-- Git remote config modal -->
    <div
      v-if="remoteModal"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
      @click.self="!remoteModal.submitting && (remoteModal = null)"
    >
      <form
        class="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900"
        @submit.prevent="submitRemote(false)"
      >
        <div class="mb-3 flex items-start justify-between gap-3">
          <div class="flex items-center gap-2">
            <div
              class="flex h-8 w-8 items-center justify-center rounded-lg bg-sky-50 text-sky-600 dark:bg-sky-950/70 dark:text-sky-300"
            >
              <Link2 class="h-4 w-4" />
            </div>
            <div>
              <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
                配置 Git 远端仓库 · {{ remoteModal.repo.name }}
              </h3>
              <p class="text-[11px] text-slate-400">
                绑定后即可直接在卡片上查看远端状态、拉取与推送
              </p>
            </div>
          </div>
          <button
            type="button"
            :disabled="remoteModal.submitting"
            class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 disabled:opacity-40 dark:hover:bg-slate-800 dark:hover:text-slate-200"
            @click="remoteModal = null"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="space-y-3">
          <div>
            <label class="mb-1 block text-[11px] font-medium text-slate-600 dark:text-slate-300">
              远端名称
            </label>
            <input
              v-model="remoteModal.name"
              type="text"
              placeholder="origin"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-sky-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </div>
          <div>
            <label class="mb-1 block text-[11px] font-medium text-slate-600 dark:text-slate-300">
              远端地址（SSH / HTTPS）
            </label>
            <input
              v-model="remoteModal.url"
              type="text"
              autofocus
              placeholder="如：git@github.com:elissa1997/asset-manage-web.git"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 font-mono text-xs text-slate-900 focus:border-sky-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </div>
          <p v-if="remoteModal.error" class="text-[11px] text-rose-600 dark:text-rose-400">
            {{ remoteModal.error }}
          </p>
        </div>

        <div class="mt-4 flex items-center justify-between">
          <button
            v-if="remoteModal.hasExisting"
            type="button"
            :disabled="remoteModal.submitting"
            class="rounded-md px-2 py-1.5 text-xs text-rose-600 hover:bg-rose-50 disabled:opacity-40 dark:text-rose-400 dark:hover:bg-rose-950/50"
            @click="submitRemote(true)"
          >
            移除远端
          </button>
          <span v-else />
          <div class="flex gap-2">
            <button
              type="button"
              :disabled="remoteModal.submitting"
              class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
              @click="remoteModal = null"
            >
              取消
            </button>
            <button
              type="submit"
              :disabled="remoteModal.submitting"
              class="rounded-md bg-sky-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-sky-700 disabled:opacity-50"
            >
              {{ remoteModal.submitting ? '保存中...' : '保存绑定' }}
            </button>
          </div>
        </div>
      </form>
    </div>

    <InitVcsModal
      :open="!!initModal"
      :repo="initModal?.repo ?? null"
      :initial-tab="initModal?.tab"
      :abs-path="initModal ? repoAbsPath(initModal.repo) : ''"
      @close="initModal = null"
      @done="onInitDone"
    />
  </div>
</template>
