<script setup lang="ts">
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  FolderGit2,
  GitBranch,
  RotateCcw,
  UploadCloud,
  X,
} from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { api } from '@/lib/tauri'
import type { CodeRepo, PlainFolderCheck } from '@/types'

const props = defineProps<{
  open: boolean
  repo: CodeRepo | null
  initialTab?: 'git' | 'svn'
  absPath: string
}>()

const emit = defineEmits<{
  close: []
  done: [message: string]
}>()

const DEFAULT_IGNORE_LIST = [
  'node_modules',
  'target',
  'dist',
  'dist-ssr',
  'build',
  '.idea',
  '.vscode',
  '.DS_Store',
  'Thumbs.db',
  'desktop.ini',
  '*.log',
]

const activeTab = ref<'git' | 'svn'>('git')
const checking = ref(false)
const checkInfo = ref<PlainFolderCheck | null>(null)

// Git form
const gitInitialCommit = ref(false)
const gitCommitMsg = ref('chore: initial commit')
const gitCreateGitignore = ref(true)

// Shared ignore list (reused for SVN import/svn:ignore and auto-generated .gitignore)
const ignoreText = ref(DEFAULT_IGNORE_LIST.join('\n'))

// SVN form
const svnMode = ref<'import_and_checkout' | 'checkout_only'>(
  'import_and_checkout',
)
const svnUrl = ref('')
const svnMessage = ref('Initial import')
const svnWriteIgnoreProp = ref(true)
const showSvnAuth = ref(false)
const svnUsername = ref('')
const svnPassword = ref('')

const submitting = ref(false)
const errorMsg = ref('')

const parsedIgnoreSet = computed(() => {
  const list = ignoreText.value
    .split(/[\s,，;]+/)
    .map((s) => s.trim().replace(/^\/+|\/+$/g, ''))
    .filter(Boolean)
  return new Set(list)
})

const gitMissingWarning = computed(
  () => checkInfo.value !== null && !checkInfo.value.has_git_cli,
)
const svnMissingWarning = computed(
  () => checkInfo.value !== null && !checkInfo.value.has_svn_cli,
)
const detectedHeavyDirs = computed(() => checkInfo.value?.heavy_dirs ?? [])
const hasGitignoreEntries = computed(
  () => (checkInfo.value?.gitignore_entries?.length ?? 0) > 0,
)
const showGitHeavyWarn = computed(
  () =>
    !!checkInfo.value &&
    !checkInfo.value.has_gitignore &&
    !gitCreateGitignore.value &&
    checkInfo.value.heavy_dirs.length > 0,
)

function buildSmartIgnoreList(info: PlainFolderCheck | null): string[] {
  const merged: string[] = []
  const pushUnique = (raw: string) => {
    const clean = raw.trim().replace(/^\/+|\/+$/g, '')
    if (clean && !merged.includes(clean)) merged.push(clean)
  }
  if (info?.gitignore_entries.length) {
    info.gitignore_entries.forEach(pushUnique)
  }
  if (info?.heavy_dirs.length) {
    info.heavy_dirs.forEach(pushUnique)
  }
  DEFAULT_IGNORE_LIST.forEach(pushUnique)
  return merged
}

function toggleIgnoreChip(name: string) {
  const list = [...parsedIgnoreSet.value]
  const idx = list.indexOf(name)
  if (idx >= 0) {
    list.splice(idx, 1)
  } else {
    list.push(name)
  }
  ignoreText.value = list.join('\n')
}

function resetIgnoresToDefault() {
  ignoreText.value = buildSmartIgnoreList(checkInfo.value).join('\n')
}

function applyGitignoreOnly() {
  if (!checkInfo.value?.gitignore_entries.length) return
  ignoreText.value = checkInfo.value.gitignore_entries.join('\n')
}

async function runInspect() {
  if (!props.repo) return
  checking.value = true
  try {
    const info = await api.inspectPlainFolder(props.repo.id)
    checkInfo.value = info
    ignoreText.value = buildSmartIgnoreList(info).join('\n')
    gitCreateGitignore.value = !info.has_gitignore
    gitInitialCommit.value =
      info.has_gitignore || gitCreateGitignore.value || info.heavy_dirs.length === 0
  } catch {
    checkInfo.value = null
    ignoreText.value = DEFAULT_IGNORE_LIST.join('\n')
  } finally {
    checking.value = false
  }
}

watch(
  () => [props.open, props.repo?.id],
  ([isOpen]) => {
    if (isOpen && props.repo) {
      activeTab.value = props.initialTab ?? 'git'
      gitCommitMsg.value = 'chore: initial commit'
      svnMode.value = 'import_and_checkout'
      svnUrl.value = ''
      svnMessage.value = 'Initial import'
      svnWriteIgnoreProp.value = true
      showSvnAuth.value = false
      svnUsername.value = ''
      svnPassword.value = ''
      errorMsg.value = ''
      submitting.value = false
      void runInspect()
    }
  },
  { immediate: true },
)

async function handleSubmit() {
  if (!props.repo) return
  errorMsg.value = ''

  if (activeTab.value === 'git') {
    submitting.value = true
    try {
      const msg = await api.vcsInitGit(
        props.repo.id,
        gitInitialCommit.value,
        gitCommitMsg.value,
        gitCreateGitignore.value && !checkInfo.value?.has_gitignore,
        ignoreText.value,
      )
      emit('done', msg)
    } catch (err) {
      errorMsg.value = String(err)
    } finally {
      submitting.value = false
    }
    return
  }

  // SVN
  if (!svnUrl.value.trim()) {
    errorMsg.value = '请输入已在 SVN 服务器建好的空目录地址'
    return
  }
  submitting.value = true
  try {
    const msg = await api.vcsImportSvn({
      repoId: props.repo.id,
      url: svnUrl.value.trim(),
      mode: svnMode.value,
      message: svnMessage.value.trim() || 'Initial import',
      ignores: ignoreText.value,
      writeSvnIgnore: svnWriteIgnoreProp.value,
      username: svnUsername.value,
      password: svnPassword.value,
    })
    emit('done', msg)
  } catch (err) {
    errorMsg.value = String(err)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div
    v-if="open && repo"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
    @click.self="!submitting && emit('close')"
  >
    <form
      class="flex max-h-[88vh] w-full max-w-lg flex-col overflow-hidden rounded-xl border border-slate-200 bg-white shadow-xl dark:border-slate-700 dark:bg-slate-900"
      @submit.prevent="handleSubmit"
    >
      <!-- Header -->
      <div
        class="flex items-start justify-between gap-3 border-b border-slate-100 px-5 py-4 dark:border-slate-800"
      >
        <div class="flex min-w-0 items-center gap-2.5">
          <div
            class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-blue-50 text-blue-600 dark:bg-blue-950/70 dark:text-blue-300"
          >
            <FolderGit2 class="h-4 w-4" />
          </div>
          <div class="min-w-0">
            <h3 class="truncate text-sm font-semibold text-slate-900 dark:text-slate-100">
              版本控制初始化 · {{ repo.name }}
            </h3>
            <p class="truncate font-mono text-[10px] text-slate-400" :title="absPath">
              {{ absPath }}
            </p>
          </div>
        </div>
        <button
          type="button"
          :disabled="submitting"
          class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 disabled:opacity-40 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <!-- Tabs -->
      <div
        class="grid grid-cols-2 gap-1.5 border-b border-slate-100 bg-slate-50/70 px-5 py-2.5 dark:border-slate-800 dark:bg-slate-950/40"
      >
        <button
          type="button"
          :class="[
            'inline-flex items-center justify-center gap-1.5 rounded-md py-1.5 text-xs font-medium transition-colors',
            activeTab === 'git'
              ? 'bg-white text-orange-700 shadow-xs ring-1 ring-orange-200 dark:bg-slate-800 dark:text-orange-300 dark:ring-orange-800/70'
              : 'text-slate-500 hover:bg-white/60 dark:text-slate-400',
          ]"
          @click="activeTab = 'git'; errorMsg = ''"
        >
          <GitBranch class="h-3.5 w-3.5" />
          初始化 Git 仓库
        </button>
        <button
          type="button"
          :class="[
            'inline-flex items-center justify-center gap-1.5 rounded-md py-1.5 text-xs font-medium transition-colors',
            activeTab === 'svn'
              ? 'bg-white text-sky-700 shadow-xs ring-1 ring-sky-200 dark:bg-slate-800 dark:text-sky-300 dark:ring-sky-800/70'
              : 'text-slate-500 hover:bg-white/60 dark:text-slate-400',
          ]"
          @click="activeTab = 'svn'; errorMsg = ''"
        >
          <UploadCloud class="h-3.5 w-3.5" />
          上传 / 关联 SVN
        </button>
      </div>

      <!-- Body -->
      <div class="flex-1 space-y-3.5 overflow-y-auto px-5 py-4 text-xs">
        <!-- Git panel -->
        <template v-if="activeTab === 'git'">
          <div
            v-if="gitMissingWarning"
            class="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-[11px] text-rose-700 dark:border-rose-800/70 dark:bg-rose-950/40 dark:text-rose-300"
          >
            未检测到本机 `git` 命令行工具，请先安装 Git 并加入 PATH。
          </div>

          <div class="flex items-center gap-1.5 text-[11px] text-slate-500 dark:text-slate-400">
            <CheckCircle2
              v-if="checkInfo?.has_gitignore"
              class="h-3.5 w-3.5 text-emerald-500"
            />
            <AlertTriangle
              v-else-if="!checking"
              class="h-3.5 w-3.5 text-amber-500"
            />
            <span v-if="checkInfo?.has_gitignore">
              已检测到 `.gitignore` 文件（{{ checkInfo.gitignore_entries.length }} 条顶层规则）
            </span>
            <span v-else-if="!checking">
              未检测到 `.gitignore`，可下方自动生成（避免误提交依赖目录）
            </span>
            <span v-else>正在检查目录环境...</span>
          </div>

          <label
            v-if="checkInfo && !checkInfo.has_gitignore"
            class="flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-200"
          >
            <input
              v-model="gitCreateGitignore"
              type="checkbox"
              class="h-3.5 w-3.5 rounded border-slate-300 text-orange-600 focus:ring-orange-500"
            />
            自动生成 `.gitignore`（使用下方忽略规则）
          </label>

          <label class="flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-200">
            <input
              v-model="gitInitialCommit"
              type="checkbox"
              class="h-3.5 w-3.5 rounded border-slate-300 text-orange-600 focus:ring-orange-500"
            />
            初始化后立即创建首次提交（`git add -A && git commit`）
          </label>

          <div v-if="gitInitialCommit">
            <label class="mb-1 block text-[11px] font-medium text-slate-600 dark:text-slate-300">
              首次提交说明
            </label>
            <input
              v-model="gitCommitMsg"
              type="text"
              placeholder="chore: initial commit"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs focus:border-orange-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
            />
          </div>

          <p
            v-if="gitInitialCommit && showGitHeavyWarn"
            class="text-[11px] text-amber-600 dark:text-amber-400"
          >
            提醒：未开启 `.gitignore`，立即执行 `git add -A` 可能会将依赖/构建目录一并提交！
          </p>
        </template>

        <!-- SVN panel -->
        <template v-else>
          <div
            v-if="svnMissingWarning"
            class="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-[11px] text-rose-700 dark:border-rose-800/70 dark:bg-rose-950/40 dark:text-rose-300"
          >
            未检测到 `svn.exe` 命令行工具。如已安装 TortoiseSVN，请重新运行其安装包并勾选
            <b>command line client tools</b>。
          </div>

          <div class="space-y-2">
            <label
              :class="[
                'flex cursor-pointer items-start gap-2 rounded-lg border p-2.5 transition-colors',
                svnMode === 'import_and_checkout'
                  ? 'border-sky-300 bg-sky-50/70 dark:border-sky-700 dark:bg-sky-950/40'
                  : 'border-slate-200 dark:border-slate-700',
              ]"
            >
              <input
                v-model="svnMode"
                type="radio"
                value="import_and_checkout"
                class="mt-0.5 text-sky-600"
              />
              <div>
                <div class="font-medium text-slate-800 dark:text-slate-100">
                  上传并转为工作副本（推荐）
                </div>
                <div class="mt-0.5 text-[10px] text-slate-500 dark:text-slate-400">
                  先 `svn import` 上传目录内容到服务器空目录，再 `svn checkout --force` 原地生成 `.svn`
                </div>
              </div>
            </label>

            <label
              :class="[
                'flex cursor-pointer items-start gap-2 rounded-lg border p-2.5 transition-colors',
                svnMode === 'checkout_only'
                  ? 'border-sky-300 bg-sky-50/70 dark:border-sky-700 dark:bg-sky-950/40'
                  : 'border-slate-200 dark:border-slate-700',
              ]"
            >
              <input
                v-model="svnMode"
                type="radio"
                value="checkout_only"
                class="mt-0.5 text-sky-600"
              />
              <div>
                <div class="font-medium text-slate-800 dark:text-slate-100">
                  仅关联已有空目录（不自动上传）
                </div>
                <div class="mt-0.5 text-[10px] text-slate-500 dark:text-slate-400">
                  只执行 `svn checkout --force` 绑定 `.svn`，之后可在 TortoiseSVN 中手动勾选添加与提交
                </div>
              </div>
            </label>
          </div>

          <div>
            <label class="mb-1 block text-[11px] font-medium text-slate-600 dark:text-slate-300">
              SVN 服务器空目录地址 <span class="text-rose-500">*</span>
            </label>
            <input
              v-model="svnUrl"
              type="text"
              placeholder="如：https://svn.company.com/repos/asset_manage/backend"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 font-mono text-xs focus:border-sky-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
            />
          </div>

          <div v-if="svnMode === 'import_and_checkout'">
            <label class="mb-1 block text-[11px] font-medium text-slate-600 dark:text-slate-300">
              导入提交说明
            </label>
            <input
              v-model="svnMessage"
              type="text"
              placeholder="Initial import"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs focus:border-sky-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
            />
          </div>

          <label class="flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-200">
            <input
              v-model="svnWriteIgnoreProp"
              type="checkbox"
              class="h-3.5 w-3.5 rounded border-slate-300 text-sky-600 focus:ring-sky-500"
            />
            关联后自动写入 `svn:ignore` 属性（让 TortoiseSVN 与状态列表保持干净）
          </label>
        </template>

        <!-- Smart Ignore Manager (shown for SVN always, or Git when generating .gitignore) -->
        <div
          v-if="activeTab === 'svn' || (checkInfo && !checkInfo.has_gitignore && gitCreateGitignore)"
          class="space-y-2 rounded-lg border border-slate-200 bg-slate-50/70 p-3 dark:border-slate-700 dark:bg-slate-800/40"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-1.5 text-[11px] font-medium text-slate-700 dark:text-slate-200">
              智能忽略列表（{{ parsedIgnoreSet.size }} 项）
              <span
                v-if="hasGitignoreEntries && activeTab === 'svn'"
                class="rounded-full bg-emerald-50 px-1.5 py-0 text-[10px] font-normal text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300"
              >
                已合并 .gitignore
              </span>
            </div>
            <div class="flex items-center gap-2 text-[10px]">
              <button
                v-if="hasGitignoreEntries && activeTab === 'svn'"
                type="button"
                class="text-sky-600 hover:underline dark:text-sky-400"
                @click="applyGitignoreOnly"
              >
                仅用 .gitignore
              </button>
              <button
                type="button"
                class="inline-flex items-center gap-0.5 text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                @click="resetIgnoresToDefault"
              >
                <RotateCcw class="h-3 w-3" />
                恢复智能默认
              </button>
            </div>
          </div>

          <div v-if="detectedHeavyDirs.length > 0" class="flex flex-wrap items-center gap-1.5">
            <span class="text-[10px] text-slate-400">当前目录检测到：</span>
            <button
              v-for="dir in detectedHeavyDirs"
              :key="dir"
              type="button"
              :class="[
                'inline-flex items-center gap-1 rounded-full border px-2 py-0.5 font-mono text-[10px] transition-colors',
                parsedIgnoreSet.has(dir)
                  ? 'border-emerald-300 bg-emerald-50 text-emerald-700 dark:border-emerald-800 dark:bg-emerald-950/60 dark:text-emerald-300'
                  : 'border-slate-200 bg-white text-slate-400 line-through dark:border-slate-700 dark:bg-slate-800',
              ]"
              @click="toggleIgnoreChip(dir)"
            >
              <Check v-if="parsedIgnoreSet.has(dir)" class="h-2.5 w-2.5" />
              {{ dir }}
            </button>
          </div>

          <textarea
            v-model="ignoreText"
            rows="3"
            placeholder="每行或空格/逗号分隔一个忽略项，如 node_modules、dist、*.log"
            class="w-full resize-none rounded-md border border-slate-200 bg-white px-2.5 py-1.5 font-mono text-[11px] leading-relaxed text-slate-700 focus:border-sky-500 focus:outline-none dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200"
          />
          <p class="text-[10px] text-slate-400">
            点击上方徽标可快速勾选/取消；被忽略的文件或目录仍完整保留在本地磁盘
          </p>
        </div>

        <!-- Optional SVN auth -->
        <div v-if="activeTab === 'svn'">
          <button
            type="button"
            class="text-[11px] text-sky-600 hover:underline dark:text-sky-400"
            @click="showSvnAuth = !showSvnAuth"
          >
            {{ showSvnAuth ? '收起' : '展开' }}账号密码（可选，留空则复用 TortoiseSVN 已缓存凭证）
          </button>
          <div v-if="showSvnAuth" class="mt-2 grid grid-cols-2 gap-2">
            <input
              v-model="svnUsername"
              type="text"
              autocomplete="off"
              placeholder="SVN 用户名"
              class="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs focus:border-sky-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
            />
            <input
              v-model="svnPassword"
              type="password"
              autocomplete="new-password"
              placeholder="SVN 密码（不保存）"
              class="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs focus:border-sky-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
            />
          </div>
        </div>

        <p
          v-if="errorMsg"
          class="rounded-md bg-rose-50 px-3 py-2 text-[11px] text-rose-700 dark:bg-rose-950/50 dark:text-rose-300"
        >
          {{ errorMsg }}
        </p>
      </div>

      <!-- Footer -->
      <div
        class="flex items-center justify-end gap-2 border-t border-slate-100 px-5 py-3.5 dark:border-slate-800"
      >
        <button
          type="button"
          :disabled="submitting"
          class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:text-slate-300"
          @click="emit('close')"
        >
          取消
        </button>
        <button
          type="submit"
          :disabled="submitting || (activeTab === 'git' ? gitMissingWarning : svnMissingWarning)"
          :class="[
            'rounded-md px-4 py-1.5 text-xs font-medium text-white disabled:opacity-50',
            activeTab === 'git'
              ? 'bg-orange-600 hover:bg-orange-700'
              : 'bg-sky-600 hover:bg-sky-700',
          ]"
        >
          {{
            submitting
              ? activeTab === 'git'
                ? '初始化中...'
                : '处理中...'
              : activeTab === 'git'
                ? '立即初始化 Git'
                : svnMode === 'import_and_checkout'
                  ? '上传并关联 SVN'
                  : '关联 SVN 空目录'
          }}
        </button>
      </div>
    </form>
  </div>
</template>
