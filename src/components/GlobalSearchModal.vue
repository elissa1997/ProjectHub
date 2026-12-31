<script setup lang="ts">
import {
  CheckSquare,
  CornerDownLeft,
  File,
  Folder,
  FolderKanban,
  Search,
  StickyNote,
  X,
} from 'lucide-vue-next'
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import {
  getFileTagClass,
  MODULE_META,
  type GlobalSearchResult,
} from '@/types'

const store = useAppStore()

const inputRef = ref<HTMLInputElement | null>(null)
const query = ref('')
const results = ref<GlobalSearchResult[]>([])
const loading = ref(false)
const activeIndex = ref(0)

let debounceTimer: number | undefined

const kindMeta: Record<
  GlobalSearchResult['kind'],
  { label: string; className: string }
> = {
  project: {
    label: '项目',
    className:
      'bg-blue-50 text-blue-700 dark:bg-blue-950/60 dark:text-blue-300',
  },
  task: {
    label: '任务',
    className:
      'bg-violet-50 text-violet-700 dark:bg-violet-950/60 dark:text-violet-300',
  },
  note: {
    label: '备注',
    className:
      'bg-amber-50 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300',
  },
  file: {
    label: '资料',
    className:
      'bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300',
  },
}

async function runSearch(q: string) {
  const trimmed = q.trim()
  if (!trimmed || !store.workspace) {
    results.value = []
    loading.value = false
    return
  }
  loading.value = true
  try {
    const res = await api.globalSearch(trimmed, 50)
    if (query.value.trim() !== trimmed) return
    results.value = res
    activeIndex.value = 0
  } catch (err) {
    store.showToast(String(err), 'error')
  } finally {
    loading.value = false
  }
}

watch(query, (val) => {
  if (debounceTimer) window.clearTimeout(debounceTimer)
  if (!val.trim()) {
    results.value = []
    loading.value = false
    return
  }
  loading.value = true
  debounceTimer = window.setTimeout(() => void runSearch(val), 150)
})

watch(
  () => store.showGlobalSearch,
  async (open) => {
    if (open) {
      query.value = ''
      results.value = []
      activeIndex.value = 0
      await nextTick()
      inputRef.value?.focus()
    }
  },
)

function closeModal() {
  store.showGlobalSearch = false
}

async function openResult(item: GlobalSearchResult) {
  closeModal()
  await store.selectProject(item.project_id)

  if (item.kind === 'project') {
    return
  }
  if (item.kind === 'task') {
    store.activeModule = 'tasks'
    return
  }
  if (item.module_key && item.rel_path) {
    await store.jumpToLinkedFile(item.module_key, item.rel_path)
  }
}

function handleKeydown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    if (!store.workspace) {
      store.showToast('请先选择并初始化工作目录', 'info')
      return
    }
    store.showGlobalSearch = !store.showGlobalSearch
    return
  }
  if (!store.showGlobalSearch) return

  if (e.key === 'Escape') {
    e.preventDefault()
    closeModal()
  } else if (e.key === 'ArrowDown') {
    e.preventDefault()
    if (results.value.length > 0) {
      activeIndex.value = (activeIndex.value + 1) % results.value.length
    }
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    if (results.value.length > 0) {
      activeIndex.value =
        (activeIndex.value - 1 + results.value.length) % results.value.length
    }
  } else if (e.key === 'Enter' && results.value[activeIndex.value]) {
    e.preventDefault()
    void openResult(results.value[activeIndex.value])
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
})

onBeforeUnmount(() => {
  if (debounceTimer) window.clearTimeout(debounceTimer)
  window.removeEventListener('keydown', handleKeydown)
})
</script>

<template>
  <div
    v-if="store.showGlobalSearch"
    class="fixed inset-0 z-[70] flex items-start justify-center bg-slate-900/45 px-4 pt-[12vh] backdrop-blur-[1px]"
    @click.self="closeModal"
  >
    <div
      class="flex max-h-[68vh] w-full max-w-xl flex-col overflow-hidden rounded-xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
    >
      <!-- Search input -->
      <div class="flex items-center gap-2.5 border-b border-slate-200 px-4 py-3 dark:border-slate-800">
        <Search class="h-4 w-4 shrink-0 text-slate-400" />
        <input
          ref="inputRef"
          v-model="query"
          type="text"
          placeholder="搜索全部项目、任务、资料文件名、备注与标签..."
          class="flex-1 bg-transparent text-sm text-slate-900 placeholder:text-slate-400 focus:outline-none dark:text-slate-100"
        />
        <button
          v-if="query"
          type="button"
          class="rounded p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 dark:hover:bg-slate-800"
          @click="query = ''"
        >
          <X class="h-3.5 w-3.5" />
        </button>
        <kbd
          class="rounded border border-slate-200 bg-slate-50 px-1.5 py-0.5 text-[10px] text-slate-400 dark:border-slate-700 dark:bg-slate-800"
        >
          Esc
        </kbd>
      </div>

      <!-- Results -->
      <div class="flex-1 overflow-y-auto p-2">
        <div
          v-if="!query.trim()"
          class="py-10 text-center text-xs text-slate-400"
        >
          输入关键词快速跨项目查找（支持项目名 / 任务 / 文件名 / 备注 / 标签）
        </div>
        <div
          v-else-if="loading && results.length === 0"
          class="py-10 text-center text-xs text-slate-400"
        >
          搜索中...
        </div>
        <div
          v-else-if="results.length === 0"
          class="py-10 text-center text-xs text-slate-400"
        >
          未找到与「{{ query.trim() }}」匹配的结果
        </div>
        <ul v-else class="space-y-0.5">
          <li
            v-for="(item, idx) in results"
            :key="`${item.kind}:${item.project_id}:${item.module_key ?? ''}:${item.rel_path ?? item.title}:${idx}`"
          >
            <button
              type="button"
              :class="[
                'flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-xs transition-colors',
                idx === activeIndex
                  ? 'bg-blue-50 text-blue-900 dark:bg-blue-950/70 dark:text-blue-100'
                  : 'text-slate-700 hover:bg-slate-100/80 dark:text-slate-200 dark:hover:bg-slate-800/70',
              ]"
              @mouseenter="activeIndex = idx"
              @click="openResult(item)"
            >
              <div class="flex min-w-0 flex-1 items-start gap-2.5">
                <FolderKanban
                  v-if="item.kind === 'project'"
                  class="mt-0.5 h-4 w-4 shrink-0 text-blue-500"
                />
                <CheckSquare
                  v-else-if="item.kind === 'task'"
                  class="mt-0.5 h-4 w-4 shrink-0 text-violet-500"
                />
                <StickyNote
                  v-else-if="item.kind === 'note'"
                  class="mt-0.5 h-4 w-4 shrink-0 text-amber-500"
                />
                <Folder
                  v-else-if="item.is_dir"
                  class="mt-0.5 h-4 w-4 shrink-0 text-amber-500"
                />
                <File
                  v-else
                  class="mt-0.5 h-4 w-4 shrink-0 text-emerald-500"
                />

                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-1.5">
                    <span class="truncate font-medium">{{ item.title }}</span>
                    <span
                      :class="[
                        'shrink-0 rounded px-1.5 py-0 text-[10px] font-medium leading-4',
                        kindMeta[item.kind].className,
                      ]"
                    >
                      {{ kindMeta[item.kind].label }}
                    </span>
                    <span
                      v-if="item.tag"
                      :class="[
                        'shrink-0 rounded-full border px-1.5 py-0 text-[9px] font-medium leading-4',
                        item.kind === 'note'
                          ? getFileTagClass(item.tag)
                          : 'border-slate-200 bg-slate-50 text-slate-500 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300',
                      ]"
                    >
                      {{ item.tag }}
                    </span>
                  </div>
                  <div class="mt-0.5 flex items-center gap-1.5 truncate text-[11px] text-slate-400">
                    <span>{{ item.project_name }}</span>
                    <template v-if="item.module_key && MODULE_META[item.module_key]">
                      <span>·</span>
                      <span>{{ MODULE_META[item.module_key].label }}</span>
                    </template>
                    <template v-if="item.subtitle">
                      <span>·</span>
                      <span class="truncate">{{ item.subtitle }}</span>
                    </template>
                    <template v-else-if="item.rel_path && item.rel_path !== item.title">
                      <span>·</span>
                      <span class="truncate font-mono">{{ item.rel_path }}</span>
                    </template>
                  </div>
                </div>
              </div>
              <CornerDownLeft
                v-if="idx === activeIndex"
                class="h-3.5 w-3.5 shrink-0 text-blue-500"
              />
            </button>
          </li>
        </ul>
      </div>

      <!-- Footer hints -->
      <div class="flex items-center justify-between border-t border-slate-100 bg-slate-50/70 px-4 py-2 text-[10px] text-slate-400 dark:border-slate-800 dark:bg-slate-900/60">
        <span>↑ ↓ 选择 · Enter 跳转 · Esc 关闭</span>
        <span v-if="results.length > 0">共 {{ results.length }} 条结果</span>
      </div>
    </div>
  </div>
</template>
