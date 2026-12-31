<script setup lang="ts">
import { open } from '@tauri-apps/plugin-dialog'
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Database,
  Download,
  FolderOpen,
  HardDriveDownload,
  Play,
  Plus,
  Save,
  Shield,
  Sparkles,
  Trash2,
  Wrench,
} from 'lucide-vue-next'
import { onMounted, reactive, ref } from 'vue'
import { Checkbox } from '@/components/ui/checkbox'
import { Select } from '@/components/ui/select'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import {
  FOLDER_MODULE_KEYS,
  MODULE_META,
  type ExternalTool,
  type ToolKind,
} from '@/types'

const store = useAppStore()

const workspaceInput = ref(store.workspace?.root ?? '')
const theme = ref(store.settings.theme ?? 'system')
const dropMode = ref(store.settings.drop_mode ?? 'copy')
const showTempFiles = ref(store.settings.show_temp_files === 'true')
const backupKeep = ref(store.settings.backup_keep ?? '10')
const templates = reactive<Record<string, string>>({
  ...store.folderTemplates,
})

const validityMap = reactive<Record<string, boolean>>({})
const detecting = ref(false)
const savingTool = ref(false)

const editingTool = ref<ExternalTool | null>(null)

const kindLabel: Record<ToolKind, string> = {
  editor: '编辑器',
  vcs_gui: '源码工具',
  general: '通用工具',
}

const themeOptions = [
  { value: 'light', label: '浅色' },
  { value: 'dark', label: '深色' },
  { value: 'system', label: '跟随系统' },
]

const dropModeOptions = [
  { value: 'copy', label: '复制（安全保留源文件）' },
  { value: 'move', label: '移动' },
]

const toolKindOptions = [
  { value: 'editor', label: '编辑器（代码模块主按钮）' },
  { value: 'vcs_gui', label: '源码工具（Git/SVN GUI）' },
  { value: 'general', label: '通用工具（右键打开方式）' },
]

async function validateAllTools() {
  for (const t of store.tools) {
    try {
      validityMap[t.id] = await api.validateToolPath(t.exe_path)
    } catch {
      validityMap[t.id] = false
    }
  }
}

onMounted(async () => {
  if (store.workspace) {
    await Promise.all([store.refreshSettings(), store.refreshTools()])
    theme.value = store.settings.theme ?? 'system'
    dropMode.value = store.settings.drop_mode ?? 'copy'
    showTempFiles.value = store.settings.show_temp_files === 'true'
    backupKeep.value = store.settings.backup_keep ?? '10'
    Object.assign(templates, store.folderTemplates)
    await validateAllTools()
  }
})

async function pickWorkspaceFolder() {
  const selected = await open({
    directory: true,
    multiple: false,
    title: '选择 ProjectHub 工作目录',
  })
  if (typeof selected === 'string') {
    workspaceInput.value = selected
  }
}

async function handleInitWorkspace() {
  const root = workspaceInput.value.trim()
  if (!root) {
    store.showToast('请先输入或选择工作目录路径', 'error')
    return
  }
  await store.initWorkspace(root)
  theme.value = store.settings.theme ?? 'system'
  dropMode.value = store.settings.drop_mode ?? 'copy'
  showTempFiles.value = store.settings.show_temp_files === 'true'
  backupKeep.value = store.settings.backup_keep ?? '10'
  Object.assign(templates, store.folderTemplates)
  await validateAllTools()
  store.showToast('工作区已就绪', 'success')
}

async function saveGeneralSettings() {
  if (!store.workspace) return
  await store.saveSettings({
    theme: theme.value,
    drop_mode: dropMode.value,
    show_temp_files: showTempFiles.value ? 'true' : 'false',
    backup_keep: backupKeep.value,
    module_folder_templates: JSON.stringify(templates),
  })
  store.showToast('全局设置已保存', 'success')
}

async function handleDetectTools() {
  if (!store.workspace) {
    store.showToast('请先初始化工作目录', 'info')
    return
  }
  detecting.value = true
  try {
    const detected = await api.detectLocalTools()
    let added = 0
    for (const d of detected) {
      const exists = store.tools.some(
        (t) => t.exe_path.toLowerCase() === d.exe_path.toLowerCase(),
      )
      if (!exists) {
        d.sort_order = (store.tools.length + added) * 10
        await api.saveTool(d)
        added++
      }
    }
    await store.refreshTools()
    await validateAllTools()
    store.showToast(
      added > 0
        ? `已自动探测并新增 ${added} 个本机工具`
        : `探测到 ${detected.length} 个工具，均已存在`,
      'success',
    )
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    detecting.value = false
  }
}

function startAddTool() {
  editingTool.value = {
    id: '',
    name: '',
    exe_path: '',
    args_template: '"{path}"',
    kind: 'editor',
    icon_key: 'app',
    show_in_toolbar: true,
    is_default: false,
    enabled: true,
    run_as_admin: false,
    sort_order: store.tools.length * 10,
  }
}

function startEditTool(tool: ExternalTool) {
  editingTool.value = { ...tool }
}

async function pickToolExe() {
  if (!editingTool.value) return
  const selected = await open({
    directory: false,
    multiple: false,
    title: '选择可执行文件',
    filters: [{ name: '可执行文件', extensions: ['exe', 'cmd', 'bat'] }],
  })
  if (typeof selected === 'string') {
    editingTool.value.exe_path = selected
    if (!editingTool.value.name) {
      const base = selected.split(/[\\/]/).pop()?.replace(/\.exe$/i, '') ?? ''
      editingTool.value.name = base
    }
  }
}

async function handleSaveTool() {
  if (!editingTool.value) return
  savingTool.value = true
  try {
    await api.saveTool(editingTool.value)
    editingTool.value = null
    await store.refreshTools()
    await validateAllTools()
    store.showToast('工具配置已保存', 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    savingTool.value = false
  }
}

async function handleDeleteTool(id: string) {
  try {
    await api.deleteTool(id)
    await store.refreshTools()
    store.showToast('已删除工具配置', 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function toggleToolFlag(
  tool: ExternalTool,
  field: 'show_in_toolbar' | 'enabled' | 'is_default' | 'run_as_admin',
) {
  const updated = { ...tool, [field]: !tool[field] }
  await api.saveTool(updated)
  await store.refreshTools()
}

async function moveTool(index: number, delta: -1 | 1) {
  const target = index + delta
  if (target < 0 || target >= store.tools.length) return
  const list = [...store.tools]
  const tmp = list[index]
  list[index] = list[target]
  list[target] = tmp
  for (let i = 0; i < list.length; i++) {
    await api.saveTool({ ...list[i], sort_order: i * 10 })
  }
  await store.refreshTools()
}

async function testLaunchTool(tool: ExternalTool) {
  if (!store.workspace) return
  try {
    await api.launchTool(tool.id, store.workspace.root)
    store.showToast(`已尝试启动 ${tool.name}`, 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function handleBackup() {
  try {
    const p = await api.backupWorkspace()
    store.showToast(`备份成功：${p.split(/[\\/]/).pop()}`, 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function handleExportJson() {
  try {
    const p = await api.exportJson()
    store.showToast(`已导出：${p.split(/[\\/]/).pop()}`, 'success')
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function handleOpenBackupDir() {
  try {
    await api.openBackupDir()
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}
</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto bg-slate-50 dark:bg-slate-950">
    <header
      class="sticky top-0 z-10 flex h-14 shrink-0 items-center justify-between border-b border-slate-200 bg-white px-5 dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex items-center gap-3">
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md border border-slate-200 px-2 py-1 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
          @click="store.openWorkspace()"
        >
          <ArrowLeft class="h-3.5 w-3.5" />
          返回
        </button>
        <h1 class="text-base font-semibold text-slate-900 dark:text-slate-100">
          全局设置
        </h1>
      </div>
    </header>

    <div class="mx-auto w-full max-w-4xl space-y-5 p-6">
      <!-- Workspace -->
      <section
        class="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="mb-3 flex items-center gap-2">
          <Database class="h-4 w-4 text-blue-600" />
          <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
            工作目录与数据库
          </h2>
        </div>
        <p class="mb-3 text-xs text-slate-500 dark:text-slate-400">
          所有项目与 SQLite 数据库（<code
            class="rounded bg-slate-100 px-1 py-0.5 text-[11px] dark:bg-slate-800"
            >.projecthub/workspace.db</code
          >）均存放在此目录下，换电脑直接拷走即可。
        </p>

        <div class="flex gap-2">
          <input
            v-model="workspaceInput"
            type="text"
            placeholder="例如：D:\Projects"
            class="flex-1 rounded-md border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-800 focus:border-blue-500 focus:bg-white focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:focus:bg-slate-800"
          />
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            @click="pickWorkspaceFolder"
          >
            <FolderOpen class="h-3.5 w-3.5" />
            选择目录
          </button>
          <button
            type="button"
            class="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            :disabled="store.isLoading"
            @click="handleInitWorkspace"
          >
            {{ store.isLoading ? '初始化中...' : '初始化 / 切换' }}
          </button>
        </div>
      </section>

      <!-- General + Folder templates -->
      <section
        v-if="store.workspace"
        class="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="mb-4 flex items-center justify-between">
          <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
            常规与模块目录模板
          </h2>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
            @click="saveGeneralSettings"
          >
            <Save class="h-3.5 w-3.5" />
            保存常规设置
          </button>
        </div>

        <div class="grid grid-cols-3 gap-4 pb-4">
          <div>
            <label class="mb-1 block text-xs text-slate-600 dark:text-slate-400">
              界面主题
            </label>
            <Select v-model="theme" :options="themeOptions" />
          </div>
          <div>
            <label class="mb-1 block text-xs text-slate-600 dark:text-slate-400">
              外部拖入文件默认方式
            </label>
            <Select v-model="dropMode" :options="dropModeOptions" />
          </div>
          <div>
            <label class="mb-1 block text-xs text-slate-600 dark:text-slate-400">
              自动备份保留份数
            </label>
            <input
              v-model="backupKeep"
              type="number"
              min="1"
              max="50"
              class="h-[30px] w-full rounded-md border border-slate-200 bg-white px-2.5 py-1 text-xs text-slate-800 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </div>
        </div>

        <label class="mb-4 flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
          <Checkbox v-model="showTempFiles" />
          资料模块默认显示 Office 临时锁文件（<code class="rounded bg-slate-100 px-1 dark:bg-slate-800">~$*</code>）与系统隐藏文件
        </label>

        <div class="border-t border-slate-100 pt-4 dark:border-slate-800">
          <div class="mb-2 text-xs font-medium text-slate-700 dark:text-slate-300">
            新建项目默认子目录名（建议使用纯英文，避免路径编码问题）
          </div>
          <div class="grid grid-cols-5 gap-2">
            <div v-for="key in FOLDER_MODULE_KEYS" :key="key">
              <label class="mb-1 block text-[11px] text-slate-400">
                {{ MODULE_META[key].label }}
              </label>
              <input
                v-model="templates[key]"
                type="text"
                class="w-full rounded-md border border-slate-200 bg-slate-50 px-2 py-1 text-xs text-slate-800 focus:border-blue-500 focus:bg-white focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:focus:bg-slate-800"
              />
            </div>
          </div>
        </div>
      </section>

      <!-- External tools -->
      <section
        v-if="store.workspace"
        class="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <Wrench class="h-4 w-4 text-slate-600 dark:text-slate-300" />
            <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
              外部工具与编辑器（全局配置）
            </h2>
          </div>
          <div class="flex items-center gap-2">
            <button
              type="button"
              :disabled="detecting"
              class="inline-flex items-center gap-1.5 rounded-md border border-blue-200 bg-blue-50 px-2.5 py-1.5 text-xs font-medium text-blue-700 hover:bg-blue-100 disabled:opacity-50 dark:border-blue-900 dark:bg-blue-950/60 dark:text-blue-300 dark:hover:bg-blue-900/60"
              @click="handleDetectTools"
            >
              <Sparkles class="h-3.5 w-3.5" />
              {{ detecting ? '探测中...' : '一键自动探测' }}
            </button>
            <button
              type="button"
              class="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-2.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
              @click="startAddTool"
            >
              <Plus class="h-3.5 w-3.5" />
              手动添加
            </button>
          </div>
        </div>

        <p class="mb-3 text-[11px] text-slate-400">
          代码模块与资料模块右键「打开方式」的所有外部工具按钮均由此表驱动，零硬编码。
        </p>

        <!-- Tool editor inline card -->
        <div
          v-if="editingTool"
          class="mb-4 space-y-3 rounded-lg border border-blue-200 bg-blue-50/40 p-4 dark:border-blue-900 dark:bg-blue-950/20"
        >
          <div class="grid grid-cols-3 gap-3">
            <div>
              <label class="mb-1 block text-[11px] text-slate-600 dark:text-slate-400">
                显示名称
              </label>
              <input
                v-model="editingTool.name"
                type="text"
                placeholder="如：VS Code"
                class="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800"
              />
            </div>
            <div>
              <label class="mb-1 block text-[11px] text-slate-600 dark:text-slate-400">
                分类
              </label>
              <Select
                :model-value="editingTool.kind"
                :options="toolKindOptions"
                @update:model-value="(v) => { if (editingTool) editingTool.kind = v as ToolKind }"
              />
            </div>
            <div>
              <label class="mb-1 block text-[11px] text-slate-600 dark:text-slate-400">
                参数模板
              </label>
              <input
                v-model="editingTool.args_template"
                type="text"
                placeholder='"{path}"'
                class="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800"
              />
            </div>
          </div>

          <div class="flex gap-2">
            <input
              v-model="editingTool.exe_path"
              type="text"
              placeholder="可执行文件绝对路径"
              class="flex-1 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800"
            />
            <button
              type="button"
              class="rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
              @click="pickToolExe"
            >
              选择 .exe
            </button>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-4 text-xs text-slate-700 dark:text-slate-300">
              <label class="flex cursor-pointer items-center gap-1.5">
                <Checkbox v-model="editingTool.show_in_toolbar" />
                平铺显示在工具栏
              </label>
              <label class="flex cursor-pointer items-center gap-1.5">
                <Checkbox v-model="editingTool.is_default" />
                设为同类默认
              </label>
              <label
                class="flex cursor-pointer items-center gap-1.5"
                title="仅对启动的外部工具触发 Windows UAC 提权；ProjectHub 自身保持普通权限，不影响资源管理器拖入文件"
              >
                <Checkbox v-model="editingTool.run_as_admin" />
                以管理员身份运行
              </label>
              <label class="flex cursor-pointer items-center gap-1.5">
                <Checkbox v-model="editingTool.enabled" />
                启用
              </label>
            </div>
            <div class="flex gap-2">
              <button
                type="button"
                class="rounded-md border border-slate-200 bg-white px-3 py-1 text-xs hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
                @click="editingTool = null"
              >
                取消
              </button>
              <button
                type="button"
                :disabled="savingTool"
                class="rounded-md bg-blue-600 px-3 py-1 text-xs font-medium text-white hover:bg-blue-700"
                @click="handleSaveTool"
              >
                保存工具
              </button>
            </div>
          </div>
        </div>

        <!-- Tools list -->
        <div
          v-if="store.tools.length === 0"
          class="rounded-lg border border-dashed border-slate-200 py-8 text-center text-xs text-slate-400 dark:border-slate-700"
        >
          暂无外部工具，点击右上角「一键自动探测」或「手动添加」
        </div>

        <div v-else class="divide-y divide-slate-100 rounded-lg border border-slate-200 dark:divide-slate-800 dark:border-slate-700">
          <div
            v-for="(tool, idx) in store.tools"
            :key="tool.id"
            class="flex items-center justify-between gap-3 px-3 py-2.5 text-xs"
          >
            <div class="flex min-w-0 flex-1 items-center gap-2.5">
              <span
                :class="[
                  'h-2 w-2 shrink-0 rounded-full',
                  validityMap[tool.id] ? 'bg-emerald-500' : 'bg-rose-500',
                ]"
                :title="validityMap[tool.id] ? '路径有效' : '路径不存在'"
              />
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                  <span class="font-medium text-slate-800 dark:text-slate-100">{{
                    tool.name
                  }}</span>
                  <span
                    class="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] text-slate-500 dark:bg-slate-800 dark:text-slate-400"
                  >
                    {{ kindLabel[tool.kind] ?? tool.kind }}
                  </span>
                  <span
                    v-if="tool.is_default"
                    class="rounded bg-blue-50 px-1.5 py-0.5 text-[10px] text-blue-600 dark:bg-blue-950/60 dark:text-blue-300"
                  >
                    默认
                  </span>
                </div>
                <div class="truncate text-[11px] text-slate-400">
                  {{ tool.exe_path }}
                </div>
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-2">
              <button
                type="button"
                :class="[
                  'inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] border transition-colors',
                  tool.run_as_admin
                    ? 'border-amber-200 bg-amber-50 text-amber-700 hover:bg-amber-100 dark:border-amber-800/80 dark:bg-amber-950/60 dark:text-amber-300 dark:hover:bg-amber-900/60'
                    : 'border-slate-200 text-slate-400 hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800',
                ]"
                title="开启后仅对该工具触发 UAC 管理员启动；ProjectHub 自身保持普通权限，不影响文件拖入"
                @click="toggleToolFlag(tool, 'run_as_admin')"
              >
                <Shield class="h-3 w-3" />
                管理员
              </button>
              <button
                type="button"
                :class="[
                  'rounded px-2 py-0.5 text-[11px] border transition-colors',
                  tool.show_in_toolbar
                    ? 'border-blue-200 bg-blue-50 text-blue-700 hover:bg-blue-100 dark:border-blue-800 dark:bg-blue-950/50 dark:text-blue-300 dark:hover:bg-blue-900/60'
                    : 'border-slate-200 text-slate-400 hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800',
                ]"
                @click="toggleToolFlag(tool, 'show_in_toolbar')"
              >
                工具栏
              </button>
              <button
                type="button"
                class="rounded border border-slate-200 p-1 text-slate-500 hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
                title="上移"
                @click="moveTool(idx, -1)"
              >
                <ArrowUp class="h-3 w-3" />
              </button>
              <button
                type="button"
                class="rounded border border-slate-200 p-1 text-slate-500 hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
                title="下移"
                @click="moveTool(idx, 1)"
              >
                <ArrowDown class="h-3 w-3" />
              </button>
              <button
                type="button"
                class="rounded border border-slate-200 p-1 text-emerald-600 hover:bg-emerald-50 dark:border-slate-700 dark:hover:bg-emerald-950/50"
                title="测试启动"
                @click="testLaunchTool(tool)"
              >
                <Play class="h-3 w-3" />
              </button>
              <button
                type="button"
                class="rounded border border-slate-200 px-2 py-1 text-[11px] text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
                @click="startEditTool(tool)"
              >
                编辑
              </button>
              <button
                type="button"
                class="rounded border border-slate-200 p-1 text-rose-500 hover:bg-rose-50 dark:border-slate-700 dark:hover:bg-rose-950/50"
                title="删除"
                @click="handleDeleteTool(tool.id)"
              >
                <Trash2 class="h-3 w-3" />
              </button>
            </div>
          </div>
        </div>
      </section>

      <!-- Backup -->
      <section
        v-if="store.workspace"
        class="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="mb-3 flex items-center gap-2">
          <HardDriveDownload class="h-4 w-4 text-slate-600 dark:text-slate-300" />
          <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
            数据备份与导出
          </h2>
        </div>
        <div class="flex flex-wrap gap-2">
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            @click="handleBackup"
          >
            <HardDriveDownload class="h-3.5 w-3.5" />
            立即备份 .db
          </button>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            @click="handleExportJson"
          >
            <Download class="h-3.5 w-3.5" />
            导出 JSON
          </button>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            @click="handleOpenBackupDir"
          >
            <FolderOpen class="h-3.5 w-3.5" />
            打开备份目录
          </button>
        </div>
      </section>
    </div>
  </div>
</template>
