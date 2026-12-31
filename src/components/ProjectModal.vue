<script setup lang="ts">
import { FolderPlus, X } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { Checkbox } from '@/components/ui/checkbox'
import { TagInput } from '@/components/ui/tag-input'
import { useAppStore } from '@/stores/app'
import {
  ENGLISH_DIR_REGEX,
  MODULE_META,
  MODULE_ORDER,
  type ModuleKey,
  type ProjectType,
} from '@/types'

const store = useAppStore()

const name = ref('')
const dirName = ref('')
const dirNameTouched = ref(false)
const description = ref('')
const tags = ref<string[]>([])
const projectType = ref<ProjectType>('software')
const enabledModules = ref<ModuleKey[]>([...MODULE_ORDER])
const initGit = ref(false)
const submitting = ref(false)
const errorMsg = ref<string | null>(null)

watch(
  () => store.showNewProjectModal,
  (open) => {
    if (open) {
      name.value = ''
      dirName.value = ''
      dirNameTouched.value = false
      description.value = ''
      tags.value = []
      projectType.value = 'software'
      enabledModules.value = [...MODULE_ORDER]
      initGit.value = false
      errorMsg.value = null
    }
  },
)

// Auto-suggest English folder name from ASCII characters if user hasn't edited dirName manually
watch(name, (val) => {
  if (dirNameTouched.value) return
  const ascii = val
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/g, '_')
    .replace(/^[_.-]+|[_.-]+$/g, '')
  if (ascii) dirName.value = ascii
})

function applyPreset(type: ProjectType) {
  projectType.value = type
  if (type === 'software') {
    enabledModules.value = [...MODULE_ORDER]
  } else {
    enabledModules.value = ['reference', 'feedback', 'delivery', 'tasks']
    initGit.value = false
  }
}

function toggleModule(key: ModuleKey) {
  const idx = enabledModules.value.indexOf(key)
  if (idx >= 0) {
    enabledModules.value.splice(idx, 1)
  } else {
    enabledModules.value.push(key)
  }
}

const isDirNameValid = computed(() => {
  const d = dirName.value.trim()
  return d.length > 0 && ENGLISH_DIR_REGEX.test(d)
})

const previewPath = computed(() => {
  const root = store.workspace?.root ?? ''
  const clean = dirName.value.trim()
  return clean ? `${root}\\${clean}` : `${root}\\<dir_name>`
})

const previewFolders = computed(() =>
  MODULE_ORDER.filter(
    (k) => enabledModules.value.includes(k) && k !== 'tasks',
  ).map((k) => store.folderTemplates[k] ?? MODULE_META[k].defaultFolder!),
)

async function handleSubmit() {
  if (!name.value.trim()) {
    errorMsg.value = '请输入项目名称'
    return
  }
  if (!dirName.value.trim()) {
    errorMsg.value = '请输入纯英文目录名'
    return
  }
  if (!isDirNameValid.value) {
    errorMsg.value = '目录名仅支持英文字母、数字、下划线(_)、连字符(-)和点(.)，不能包含中文或空格'
    return
  }
  if (enabledModules.value.length === 0) {
    errorMsg.value = '请至少勾选一个模块'
    return
  }
  submitting.value = true
  errorMsg.value = null
  try {
    await store.createProject({
      name: name.value.trim(),
      dir_name: dirName.value.trim(),
      project_type: projectType.value,
      description: description.value.trim() || null,
      tags: [...tags.value],
      enabled_modules: [...enabledModules.value],
      init_git: enabledModules.value.includes('code') && initGit.value,
    })
    store.showNewProjectModal = false
  } catch (err) {
    errorMsg.value = String(err)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div
    v-if="store.showNewProjectModal"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4 backdrop-blur-[1px]"
    @click.self="store.showNewProjectModal = false"
  >
    <div
      class="w-full max-w-lg rounded-2xl border border-slate-200 bg-white shadow-xl dark:border-slate-700 dark:bg-slate-900"
    >
      <div
        class="flex items-center justify-between border-b border-slate-100 px-5 py-4 dark:border-slate-800"
      >
        <div class="flex items-center gap-2">
          <FolderPlus class="h-4 w-4 text-blue-600" />
          <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
            新建项目
          </h2>
        </div>
        <button
          type="button"
          class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 dark:hover:bg-slate-800"
          @click="store.showNewProjectModal = false"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <form class="space-y-4 p-5" @submit.prevent="handleSubmit">
        <!-- Preset -->
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
            项目类型预设
          </label>
          <div class="grid grid-cols-2 gap-2">
            <button
              type="button"
              :class="[
                'rounded-lg border px-3 py-2 text-left text-xs transition-colors',
                projectType === 'software'
                  ? 'border-blue-500 bg-blue-50 text-blue-800 dark:bg-blue-950/60 dark:text-blue-200'
                  : 'border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800',
              ]"
              @click="applyPreset('software')"
            >
              <div class="font-semibold">软件开发项目</div>
              <div class="mt-0.5 text-[11px] opacity-75">默认开启全部 6 个模块</div>
            </button>
            <button
              type="button"
              :class="[
                'rounded-lg border px-3 py-2 text-left text-xs transition-colors',
                projectType === 'general'
                  ? 'border-blue-500 bg-blue-50 text-blue-800 dark:bg-blue-950/60 dark:text-blue-200'
                  : 'border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800',
              ]"
              @click="applyPreset('general')"
            >
              <div class="font-semibold">普通项目</div>
              <div class="mt-0.5 text-[11px] opacity-75">默认关闭代码与 UI 设计</div>
            </button>
          </div>
        </div>

        <!-- Name & English dir_name -->
        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
              项目名称（显示名，任意字符）
            </label>
            <input
              v-model="name"
              type="text"
              autofocus
              placeholder="例如：GIS数据平台二期"
              class="w-full rounded-md border border-slate-200 bg-white px-3 py-2 text-xs text-slate-900 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </div>
          <div>
            <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
              目录名（纯英文）
            </label>
            <input
              v-model="dirName"
              type="text"
              placeholder="例如：gis_platform_v2"
              :class="[
                'w-full rounded-md border bg-white px-3 py-2 text-xs text-slate-900 focus:outline-none dark:bg-slate-800 dark:text-slate-100',
                dirName.trim() && !isDirNameValid
                  ? 'border-rose-400 focus:border-rose-500 dark:border-rose-600'
                  : 'border-slate-200 focus:border-blue-500 dark:border-slate-700',
              ]"
              @input="dirNameTouched = true"
            />
          </div>
        </div>
        <p class="-mt-2 truncate text-[11px] text-slate-400">
          将创建于：{{ previewPath }}
          <span
            v-if="dirName.trim() && !isDirNameValid"
            class="ml-1 text-rose-500"
          >
            （仅支持英文字母、数字、_ - .）
          </span>
        </p>

        <!-- Description -->
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
            项目简介（可选）
          </label>
          <input
            v-model="description"
            type="text"
            placeholder="简短说明项目用途"
            class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
          />
        </div>

        <!-- Tags -->
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
            标签（可选，如开发语言）
          </label>
          <TagInput v-model="tags" />
        </div>

        <!-- Modules -->
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
            启用模块
          </label>
          <div class="grid grid-cols-3 gap-2">
            <label
              v-for="key in MODULE_ORDER"
              :key="key"
              class="flex cursor-pointer items-center gap-2 rounded-md border border-slate-200 px-2.5 py-1.5 text-xs hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
            >
              <Checkbox
                :model-value="enabledModules.includes(key)"
                @update:model-value="toggleModule(key)"
              />
              <span class="text-slate-700 dark:text-slate-200">{{
                MODULE_META[key].label
              }}</span>
            </label>
          </div>
          <p
            v-if="previewFolders.length"
            class="mt-1.5 text-[11px] text-slate-400"
          >
            将创建子目录：{{ previewFolders.join('、') }}
          </p>
        </div>

        <!-- Optional git init -->
        <label
          v-if="enabledModules.includes('code')"
          class="flex cursor-pointer items-center gap-2 text-xs text-slate-600 dark:text-slate-300"
        >
          <Checkbox v-model="initGit" />
          在代码目录下自动执行 <code class="rounded bg-slate-100 px-1 dark:bg-slate-800">git init</code>
        </label>

        <p v-if="errorMsg" class="text-xs text-rose-600">{{ errorMsg }}</p>

        <div class="flex justify-end gap-2 pt-2">
          <button
            type="button"
            class="rounded-md border border-slate-200 px-3.5 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
            @click="store.showNewProjectModal = false"
          >
            取消
          </button>
          <button
            type="submit"
            :disabled="submitting"
            class="rounded-md bg-blue-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
          >
            {{ submitting ? '创建中...' : '创建并打开' }}
          </button>
        </div>
      </form>
    </div>
  </div>
</template>
