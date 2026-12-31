<script setup lang="ts">
import { SlidersHorizontal, Trash2, X } from 'lucide-vue-next'
import { ref, watch } from 'vue'
import { Checkbox } from '@/components/ui/checkbox'
import { Select } from '@/components/ui/select'
import { TagInput } from '@/components/ui/tag-input'
import { useAppStore } from '@/stores/app'
import {
  ENGLISH_DIR_REGEX,
  MODULE_META,
  MODULE_ORDER,
  type ModuleKey,
  type ProjectStatus,
} from '@/types'

const store = useAppStore()

const statusOptions = [
  { value: 'active', label: '进行中' },
  { value: 'paused', label: '已暂停' },
  { value: 'archived', label: '已归档' },
]

const name = ref('')
const dirName = ref('')
const description = ref('')
const tags = ref<string[]>([])
const status = ref<ProjectStatus>('active')
const isPinned = ref(false)
const moduleChecks = ref<Record<ModuleKey, boolean>>({
  code: true,
  reference: true,
  ui_design: true,
  feedback: true,
  delivery: true,
  tasks: true,
})
const confirmDeleteFiles = ref(false)
const showDeletePanel = ref(false)
const saving = ref(false)
const errorMsg = ref<string | null>(null)

watch(
  () => store.showProjectSettingsModal,
  (open) => {
    const p = store.activeProject
    if (open && p) {
      name.value = p.name
      dirName.value = p.dir_name
      description.value = p.description ?? ''
      tags.value = [...(p.tags ?? [])]
      status.value = p.status
      isPinned.value = p.is_pinned
      showDeletePanel.value = false
      confirmDeleteFiles.value = false
      errorMsg.value = null
      const checks: Record<ModuleKey, boolean> = {
        code: false,
        reference: false,
        ui_design: false,
        feedback: false,
        delivery: false,
        tasks: false,
      }
      for (const m of p.modules) {
        checks[m.module_key] = m.enabled
      }
      moduleChecks.value = checks
    }
  },
)

async function handleSave() {
  const p = store.activeProject
  if (!p) return
  if (!name.value.trim()) {
    errorMsg.value = '项目名称不能为空'
    return
  }
  const trimmedDir = dirName.value.trim()
  if (trimmedDir !== p.dir_name && !ENGLISH_DIR_REGEX.test(trimmedDir)) {
    errorMsg.value = '新目录名仅支持纯英文、数字、下划线(_)、连字符(-)和点(.)'
    return
  }
  saving.value = true
  errorMsg.value = null
  try {
    await store.updateProject(p.id, {
      name: name.value.trim(),
      dir_name: trimmedDir,
      description: description.value.trim() || null,
      tags: [...tags.value],
      status: status.value,
      is_pinned: isPinned.value,
    })

    const nextModules = MODULE_ORDER.map((key, idx) => {
      const existing = p.modules.find((m) => m.module_key === key)
      return {
        project_id: p.id,
        module_key: key,
        enabled: !!moduleChecks.value[key],
        folder_name:
          existing?.folder_name ??
          (key === 'tasks' ? null : store.folderTemplates[key] ?? MODULE_META[key].defaultFolder),
        sort_order: idx,
      }
    })
    await store.updateProjectModules(p.id, nextModules)
    store.showToast('项目设置已保存', 'success')
    store.showProjectSettingsModal = false
  } catch (err) {
    errorMsg.value = String(err)
  } finally {
    saving.value = false
  }
}

async function handleDelete() {
  const p = store.activeProject
  if (!p) return
  saving.value = true
  try {
    await store.deleteProject(p.id, confirmDeleteFiles.value)
    store.showProjectSettingsModal = false
  } catch (err) {
    errorMsg.value = String(err)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div
    v-if="store.showProjectSettingsModal && store.activeProject"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4 backdrop-blur-[1px]"
    @click.self="store.showProjectSettingsModal = false"
  >
    <div
      class="w-full max-w-lg rounded-2xl border border-slate-200 bg-white shadow-xl dark:border-slate-700 dark:bg-slate-900"
    >
      <div
        class="flex items-center justify-between border-b border-slate-100 px-5 py-4 dark:border-slate-800"
      >
        <div class="flex items-center gap-2">
          <SlidersHorizontal class="h-4 w-4 text-blue-600" />
          <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
            项目设置
          </h2>
        </div>
        <button
          type="button"
          class="rounded-md p-1 text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="store.showProjectSettingsModal = false"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <div class="space-y-4 p-5">
        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
              项目名称（显示名）
            </label>
            <input
              v-model="name"
              type="text"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </div>
          <div>
            <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
              目录名（纯英文）
            </label>
            <input
              v-model="dirName"
              type="text"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </div>
        </div>
        <p class="-mt-2 text-[11px] text-slate-400">
          修改目录名会自动重命名磁盘文件夹；仅改项目名称不影响磁盘路径。
        </p>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
              项目状态
            </label>
            <Select
              :model-value="status"
              :options="statusOptions"
              @update:model-value="(v) => (status = v as ProjectStatus)"
            />
          </div>
          <div class="flex items-end pb-1">
            <label class="flex h-7 cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
              <Checkbox v-model="isPinned" />
              置顶显示在侧边栏
            </label>
          </div>
        </div>

        <div>
          <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
            简介
          </label>
          <input
            v-model="description"
            type="text"
            class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
          />
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
            标签（如开发语言、技术栈）
          </label>
          <TagInput v-model="tags" />
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
            模块开关（关闭仅隐藏 Tab，绝不删除磁盘文件夹）
          </label>
          <div class="grid grid-cols-3 gap-2">
            <label
              v-for="key in MODULE_ORDER"
              :key="key"
              class="flex cursor-pointer items-center gap-2 rounded-md border border-slate-200 px-2.5 py-1.5 text-xs hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800/70"
            >
              <Checkbox v-model="moduleChecks[key]" />
              <span class="text-slate-700 dark:text-slate-200">{{
                MODULE_META[key].label
              }}</span>
            </label>
          </div>
        </div>

        <!-- Danger zone -->
        <div class="rounded-lg border border-rose-200/70 bg-rose-50/40 p-3 dark:border-rose-900/60 dark:bg-rose-950/20">
          <div class="flex items-center justify-between">
            <span class="text-xs font-medium text-rose-700 dark:text-rose-300">
              移除项目
            </span>
            <button
              v-if="!showDeletePanel"
              type="button"
              class="inline-flex items-center gap-1 rounded-md border border-rose-200 bg-white px-2 py-1 text-[11px] font-medium text-rose-600 hover:bg-rose-50 dark:border-rose-800 dark:bg-slate-900 dark:text-rose-400 dark:hover:bg-rose-950/50"
              @click="showDeletePanel = true"
            >
              <Trash2 class="h-3 w-3" />
              删除 / 移除
            </button>
          </div>
          <div v-if="showDeletePanel" class="mt-2 space-y-2">
            <label class="flex cursor-pointer items-center gap-2 text-[11px] text-rose-700 dark:text-rose-300">
              <Checkbox
                v-model="confirmDeleteFiles"
                class="data-[state=checked]:border-rose-600 data-[state=checked]:bg-rose-600 dark:data-[state=checked]:border-rose-500 dark:data-[state=checked]:bg-rose-500"
              />
              同时将磁盘项目目录移至 Windows 回收站（谨慎勾选）
            </label>
            <div class="flex justify-end gap-2">
              <button
                type="button"
                class="rounded px-2 py-1 text-[11px] text-slate-600 hover:bg-white dark:text-slate-300 dark:hover:bg-slate-800"
                @click="showDeletePanel = false"
              >
                取消
              </button>
              <button
                type="button"
                :disabled="saving"
                class="rounded bg-rose-600 px-2.5 py-1 text-[11px] font-medium text-white hover:bg-rose-700"
                @click="handleDelete"
              >
                确认{{ confirmDeleteFiles ? '移至回收站' : '移除登记' }}
              </button>
            </div>
          </div>
        </div>

        <p v-if="errorMsg" class="text-xs text-rose-600">{{ errorMsg }}</p>

        <div class="flex justify-end gap-2 pt-1">
          <button
            type="button"
            class="rounded-md border border-slate-200 px-3.5 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
            @click="store.showProjectSettingsModal = false"
          >
            取消
          </button>
          <button
            type="button"
            :disabled="saving"
            class="rounded-md bg-blue-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            @click="handleSave"
          >
            保存设置
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
