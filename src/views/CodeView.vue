<script setup lang="ts">
import {
  ArrowDownToLine,
  ChevronDown,
  ChevronRight,
  ExternalLink,
  FolderGit2,
  FolderOpen,
  GitBranch,
  GitCommitHorizontal,
  History,
  RefreshCw,
  ScanSearch,
  UploadCloud,
  X,
} from 'lucide-vue-next'
import { computed, onMounted, reactive, ref, watch } from 'vue'
import InitVcsModal from '@/components/code/InitVcsModal.vue'
import { Select } from '@/components/ui/select'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import type { CodeRepo, RepoStatus, VcsCommit } from '@/types'

const store = useAppStore()

const repos = ref<CodeRepo[]>([])
const scanning = ref(false)
const statusMap = reactive<Record<string, RepoStatus | null>>({})
const logMap = reactive<Record<string, VcsCommit[]>>({})
const errorMap = reactive<Record<string, string | null>>({})
const expandedIds = reactive<Record<string, boolean>>({})
const updatingMap = reactive<Record<string, boolean>>({})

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

function openInitModal(repo: CodeRepo, tab: 'git' | 'svn' = 'git') {
  initModal.value = { repo, tab }
}

async function onInitDone(message: string) {
  initModal.value = null
  store.showToast(message, 'success')
  await scanAndLoad()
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
        <GitBranch class="h-4 w-4 text-slate-500" />
        <h2 class="text-sm font-semibold text-slate-800 dark:text-slate-100">
          代码目录与仓库（{{ repos.length }}）
        </h2>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          v-if="store.toolbarTools.length === 0"
          type="button"
          class="rounded-md border border-dashed border-slate-300 px-2.5 py-1.5 text-[11px] text-slate-500 hover:bg-white dark:border-slate-700"
          @click="store.openSettings()"
        >
          + 前往全局设置配置编辑器
        </button>
        <button
          type="button"
          :disabled="scanning"
          class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
          @click="scanAndLoad"
        >
          <ScanSearch class="h-3.5 w-3.5" />
          {{ scanning ? '扫描中...' : '重新扫描仓库' }}
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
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
        将代码文件夹或 Git / SVN 仓库放到本项目的 `01_code` 目录下，然后点击「重新扫描仓库」。
      </p>
    </div>

    <!-- Repo cards -->
    <div v-else class="space-y-4">
      <div
        v-for="repo in repos"
        :key="repo.id"
        class="overflow-hidden rounded-xl border border-slate-200 bg-white dark:border-slate-800 dark:bg-slate-900"
      >
        <!-- Card header -->
        <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <button
            type="button"
            class="flex min-w-0 items-center gap-2 text-left"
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
              v-if="repo.vcs_type === 'none'"
              class="rounded-full bg-slate-100 px-2 py-0.5 text-[11px] text-slate-500 dark:bg-slate-800 dark:text-slate-400"
            >
              未托管
            </span>
            <span
              v-if="repo.vcs_type !== 'none' && statusMap[repo.id]"
              class="truncate rounded bg-slate-100 px-1.5 py-0.5 text-[11px] text-slate-600 dark:bg-slate-800 dark:text-slate-300"
            >
              {{ statusMap[repo.id]!.branch_or_url }}
            </span>
            <span
              v-if="repo.vcs_type !== 'none' && statusMap[repo.id]"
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
          </button>

          <div class="flex flex-wrap items-center gap-1.5">
            <template v-if="repo.vcs_type === 'none'">
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded-md border border-orange-200 bg-orange-50 px-2 py-1 text-xs font-medium text-orange-700 hover:bg-orange-100 dark:border-orange-800/70 dark:bg-orange-950/50 dark:text-orange-300"
                @click="openInitModal(repo, 'git')"
              >
                <GitBranch class="h-3.5 w-3.5" />
                初始化 Git
              </button>
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded-md border border-sky-200 bg-sky-50 px-2 py-1 text-xs font-medium text-sky-700 hover:bg-sky-100 dark:border-sky-800/70 dark:bg-sky-950/50 dark:text-sky-300"
                @click="openInitModal(repo, 'svn')"
              >
                <UploadCloud class="h-3.5 w-3.5" />
                上传 SVN
              </button>
            </template>
            <template v-else>
              <button
                type="button"
                :disabled="updatingMap[repo.id]"
                class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1 text-xs text-slate-700 hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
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
                type="button"
                :disabled="statusMap[repo.id]?.clean"
                class="inline-flex items-center gap-1 rounded-md border border-emerald-200 bg-emerald-50 px-2 py-1 text-xs font-medium text-emerald-700 hover:bg-emerald-100 disabled:opacity-45 dark:border-emerald-800/70 dark:bg-emerald-950/60 dark:text-emerald-300"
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

            <div class="mx-0.5 h-4 w-px bg-slate-200 dark:bg-slate-700" />

            <button
              v-for="tool in sortedEditorButtons(repo)"
              :key="tool.id"
              type="button"
              :class="[
                'inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-xs font-medium transition-colors',
                tool.id === repo.preferred_tool_id
                  ? 'bg-blue-600 text-white hover:bg-blue-700'
                  : 'border border-slate-200 bg-white text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200',
              ]"
              @click="launchToolForRepo(tool.id, repo)"
            >
              <ExternalLink class="h-3 w-3" />
              {{ tool.name }}
            </button>

            <button
              v-for="gtool in vcsGuiTools"
              :key="gtool.id"
              type="button"
              class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300"
              @click="launchToolForRepo(gtool.id, repo)"
            >
              {{ gtool.name }}
            </button>

            <button
              type="button"
              class="inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white px-2 py-1 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300"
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

        <!-- Expanded body -->
        <div
          v-if="expandedIds[repo.id]"
          class="border-t border-slate-100 bg-slate-50/50 p-4 dark:border-slate-800 dark:bg-slate-950/40"
        >
          <div
            v-if="repo.vcs_type === 'none'"
            class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-dashed border-slate-200 bg-white/80 px-4 py-3 text-xs dark:border-slate-800 dark:bg-slate-900/60"
          >
            <div class="flex min-w-0 items-center gap-2 text-slate-500 dark:text-slate-400">
              <FolderGit2 class="h-4 w-4 shrink-0 text-slate-400" />
              <span class="truncate">
                该目录尚未启用 Git 或 SVN（已支持直接用上方配置的编辑器打开）
              </span>
            </div>
            <div class="flex shrink-0 items-center gap-2">
              <button
                type="button"
                class="rounded-md bg-orange-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-orange-700"
                @click="openInitModal(repo, 'git')"
              >
                初始化 Git
              </button>
              <button
                type="button"
                class="rounded-md bg-sky-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-sky-700"
                @click="openInitModal(repo, 'svn')"
              >
                上传 / 关联 SVN
              </button>
            </div>
          </div>

          <p v-else-if="errorMap[repo.id]" class="text-xs text-rose-600">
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
                    ? '将自动暂存全部改动 (git add -A) 并创建本地提交'
                    : '将执行 svn commit（未受控 ? 文件需先手动 add）'
                }}
              </p>
            </div>
          </div>
          <button
            type="button"
            :disabled="commitModal.submitting"
            class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 disabled:opacity-40 dark:hover:bg-slate-800"
            @click="commitModal = null"
          >
            <X class="h-4 w-4" />
          </button>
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
              class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:text-slate-300"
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
