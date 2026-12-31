<script setup lang="ts">
import {
  ArrowUp,
  ChevronRight,
  File,
  FileText,
  Folder,
  Image as ImageIcon,
  Link2,
  Search,
  X,
} from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import {
  getFileTagClass,
  isImageExtension,
  MODULE_META,
  type FileEntry,
  type FileModuleKey,
} from '@/types'

const props = defineProps<{
  open: boolean
  initialModule?: FileModuleKey | null
  initialRelPath?: string | null
}>()

const emit = defineEmits<{
  close: []
  select: [payload: { moduleKey: FileModuleKey; relPath: string }]
}>()

const store = useAppStore()

const availableModules = computed<FileModuleKey[]>(() =>
  store.enabledModules.filter((k) => MODULE_META[k].isFileModule) as FileModuleKey[],
)

const activeModule = ref<FileModuleKey>('reference')
const currentSubPath = ref('')
const entries = ref<FileEntry[]>([])
const selectedEntry = ref<FileEntry | null>(null)
const filterQuery = ref('')
const loading = ref(false)

const breadcrumbs = computed(() => {
  const parts = currentSubPath.value.split('/').filter(Boolean)
  const items: Array<{ label: string; subPath: string }> = [
    { label: MODULE_META[activeModule.value]?.label ?? activeModule.value, subPath: '' },
  ]
  let acc = ''
  for (const p of parts) {
    acc = acc ? `${acc}/${p}` : p
    items.push({ label: p, subPath: acc })
  }
  return items
})

const filteredEntries = computed(() => {
  const q = filterQuery.value.trim().toLowerCase()
  if (!q) return entries.value
  return entries.value.filter(
    (e) =>
      e.name.toLowerCase().includes(q) ||
      (e.note?.toLowerCase().includes(q) ?? false) ||
      (e.tag?.toLowerCase().includes(q) ?? false),
  )
})

const effectiveSelection = computed<{ moduleKey: FileModuleKey; relPath: string } | null>(() => {
  if (selectedEntry.value) {
    return { moduleKey: activeModule.value, relPath: selectedEntry.value.rel_path }
  }
  if (currentSubPath.value) {
    return { moduleKey: activeModule.value, relPath: currentSubPath.value }
  }
  return null
})

async function loadDir() {
  const pid = store.activeProjectId
  if (!pid) return
  loading.value = true
  try {
    entries.value = await api.listDir(
      pid,
      activeModule.value,
      currentSubPath.value,
      false,
    )
  } catch (err) {
    entries.value = []
    store.showToast(String(err), 'error')
  } finally {
    loading.value = false
  }
}

function switchModule(mk: FileModuleKey) {
  if (activeModule.value === mk && !currentSubPath.value) return
  activeModule.value = mk
  currentSubPath.value = ''
  selectedEntry.value = null
  filterQuery.value = ''
  void loadDir()
}

function navigateTo(subPath: string) {
  currentSubPath.value = subPath
  selectedEntry.value = null
  filterQuery.value = ''
  void loadDir()
}

function goUp() {
  if (!currentSubPath.value) return
  const parts = currentSubPath.value.split('/').filter(Boolean)
  parts.pop()
  navigateTo(parts.join('/'))
}

function handleRowDblClick(entry: FileEntry) {
  if (entry.is_dir) {
    navigateTo(entry.rel_path)
  } else {
    emit('select', { moduleKey: activeModule.value, relPath: entry.rel_path })
  }
}

function confirmSelection() {
  if (!effectiveSelection.value) return
  emit('select', effectiveSelection.value)
}

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) return
    const mods = availableModules.value
    if (mods.length === 0) return
    if (props.initialModule && mods.includes(props.initialModule)) {
      activeModule.value = props.initialModule
    } else {
      activeModule.value = mods[0]
    }
    if (props.initialRelPath && props.initialModule === activeModule.value) {
      const parts = props.initialRelPath.split('/').filter(Boolean)
      parts.pop()
      currentSubPath.value = parts.join('/')
    } else {
      currentSubPath.value = ''
    }
    selectedEntry.value = null
    filterQuery.value = ''
    void loadDir()
  },
)
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-[60] flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
    @click.self="emit('close')"
  >
    <div
      class="flex h-[520px] max-h-[85vh] w-full max-w-xl flex-col rounded-xl border border-slate-200 bg-white shadow-xl dark:border-slate-700 dark:bg-slate-900"
    >
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-slate-100 px-5 py-3.5 dark:border-slate-800">
        <div class="flex items-center gap-2">
          <div
            class="flex h-7 w-7 items-center justify-center rounded-lg bg-blue-50 text-blue-600 dark:bg-blue-950/70 dark:text-blue-300"
          >
            <Link2 class="h-4 w-4" />
          </div>
          <div>
            <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
              选择要关联的文件或文件夹
            </h3>
            <p class="text-[11px] text-slate-400">
              仅记录项目内相对路径，不复制原文件
            </p>
          </div>
        </div>
        <button
          type="button"
          class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <div v-if="availableModules.length === 0" class="flex flex-1 items-center justify-center p-6 text-xs text-slate-400">
        当前项目没有已开启的资料模块，请先在项目设置中开启
      </div>

      <template v-else>
        <!-- Module tabs -->
        <div class="flex items-center gap-1 border-b border-slate-100 px-4 py-2 dark:border-slate-800">
          <button
            v-for="mk in availableModules"
            :key="mk"
            type="button"
            :class="[
              'rounded-md px-2.5 py-1 text-xs font-medium transition-colors',
              activeModule === mk
                ? 'bg-blue-50 text-blue-700 dark:bg-blue-950/70 dark:text-blue-300'
                : 'text-slate-500 hover:bg-slate-100 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800',
            ]"
            @click="switchModule(mk)"
          >
            {{ MODULE_META[mk].label }}
          </button>
        </div>

        <!-- Breadcrumb + filter -->
        <div class="flex items-center justify-between gap-2 border-b border-slate-100 bg-slate-50/70 px-4 py-1.5 text-xs dark:border-slate-800 dark:bg-slate-900/50">
          <div class="flex min-w-0 items-center gap-0.5 overflow-x-auto">
            <button
              type="button"
              :disabled="!currentSubPath"
              class="mr-1 rounded p-1 text-slate-500 hover:bg-slate-200/70 disabled:opacity-30 dark:hover:bg-slate-800"
              title="返回上级"
              @click="goUp"
            >
              <ArrowUp class="h-3.5 w-3.5" />
            </button>
            <template v-for="(item, idx) in breadcrumbs" :key="item.subPath">
              <ChevronRight v-if="idx > 0" class="h-3 w-3 shrink-0 text-slate-400" />
              <button
                type="button"
                class="shrink-0 rounded px-1 py-0.5 text-[11px] text-slate-600 hover:bg-slate-200/70 dark:text-slate-300 dark:hover:bg-slate-800"
                @click="navigateTo(item.subPath)"
              >
                {{ item.label }}
              </button>
            </template>
          </div>

          <div class="relative shrink-0">
            <Search class="pointer-events-none absolute top-1/2 left-2 h-3 w-3 -translate-y-1/2 text-slate-400" />
            <input
              v-model="filterQuery"
              type="text"
              placeholder="筛选..."
              class="w-32 rounded-md border border-slate-200 bg-white py-1 pr-2 pl-6 text-[11px] focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
            />
          </div>
        </div>

        <!-- Entry list -->
        <div class="flex-1 overflow-y-auto p-2" @click.self="selectedEntry = null">
          <div v-if="loading" class="py-12 text-center text-xs text-slate-400">
            读取目录中...
          </div>
          <div
            v-else-if="filteredEntries.length === 0"
            class="py-12 text-center text-xs text-slate-400"
          >
            {{ filterQuery ? '没有匹配的项' : '当前目录为空' }}
          </div>
          <div v-else class="space-y-0.5">
            <button
              v-for="entry in filteredEntries"
              :key="entry.path"
              type="button"
              :class="[
                'flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-xs transition-colors',
                selectedEntry?.path === entry.path
                  ? 'bg-blue-50 text-blue-900 ring-1 ring-blue-300 dark:bg-blue-950/70 dark:text-blue-200 dark:ring-blue-700'
                  : 'text-slate-700 hover:bg-slate-100/80 dark:text-slate-200 dark:hover:bg-slate-800/70',
              ]"
              @click="selectedEntry = entry"
              @dblclick="handleRowDblClick(entry)"
            >
              <div class="flex min-w-0 items-center gap-2">
                <Folder v-if="entry.is_dir" class="h-4 w-4 shrink-0 text-amber-500" />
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
                <span
                  v-if="entry.tag"
                  :class="['shrink-0 rounded-full border px-1.5 py-0 text-[9px] font-medium leading-4', getFileTagClass(entry.tag)]"
                >
                  {{ entry.tag }}
                </span>
              </div>
              <span
                v-if="entry.is_dir"
                class="shrink-0 text-[10px] text-slate-400"
              >
                双击进入
              </span>
            </button>
          </div>
        </div>
      </template>

      <!-- Footer -->
      <div class="flex items-center justify-between gap-3 border-t border-slate-100 px-5 py-3 dark:border-slate-800">
        <div class="min-w-0 truncate text-[11px] text-slate-500 dark:text-slate-400">
          <template v-if="effectiveSelection">
            已选：<span class="font-medium text-slate-700 dark:text-slate-200">{{
              MODULE_META[effectiveSelection.moduleKey].label
            }}</span>
            / <span class="font-mono">{{ effectiveSelection.relPath }}</span>
          </template>
          <template v-else>
            单击选中文件或文件夹（双击文件夹进入）
          </template>
        </div>
        <div class="flex shrink-0 gap-2">
          <button
            type="button"
            class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300"
            @click="emit('close')"
          >
            取消
          </button>
          <button
            type="button"
            :disabled="!effectiveSelection"
            class="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            @click="confirmSelection"
          >
            确认关联
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
