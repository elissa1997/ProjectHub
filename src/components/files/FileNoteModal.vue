<script setup lang="ts">
import { File, Folder, StickyNote, Tag, Trash2, X } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import {
  FILE_NOTE_TAG_PRESETS,
  getFileTagClass,
  type FileEntry,
} from '@/types'

const props = defineProps<{
  open: boolean
  entry: FileEntry | null
}>()

const emit = defineEmits<{
  close: []
  save: [payload: { entry: FileEntry; note: string; tag: string | null }]
}>()

const noteText = ref('')
const tagText = ref('')

const hasExisting = computed(() =>
  !!(props.entry?.note?.trim() || props.entry?.tag?.trim()),
)

watch(
  () => [props.open, props.entry],
  ([isOpen]) => {
    if (isOpen && props.entry) {
      noteText.value = props.entry.note ?? ''
      tagText.value = props.entry.tag ?? ''
    }
  },
  { immediate: true },
)

function togglePresetTag(preset: string) {
  tagText.value = tagText.value.trim() === preset ? '' : preset
}

function submit() {
  if (!props.entry) return
  emit('save', {
    entry: props.entry,
    note: noteText.value.trim(),
    tag: tagText.value.trim() || null,
  })
}

function clearAll() {
  if (!props.entry) return
  emit('save', {
    entry: props.entry,
    note: '',
    tag: null,
  })
}

function handleKeydown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
    e.preventDefault()
    submit()
  }
}
</script>

<template>
  <div
    v-if="open && entry"
    class="fixed inset-0 z-[60] flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
    @click.self="emit('close')"
  >
    <form
      class="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900"
      @submit.prevent="submit"
    >
      <div class="mb-4 flex items-start justify-between gap-3">
        <div class="flex min-w-0 items-center gap-2.5">
          <div
            class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-indigo-50 text-indigo-600 dark:bg-indigo-950/70 dark:text-indigo-300"
          >
            <StickyNote class="h-4 w-4" />
          </div>
          <div class="min-w-0">
            <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
              备注与标签
            </h3>
            <div class="mt-0.5 flex items-center gap-1 text-[11px] text-slate-400">
              <Folder v-if="entry.is_dir" class="h-3 w-3 shrink-0 text-amber-500" />
              <File v-else class="h-3 w-3 shrink-0 text-slate-400" />
              <span class="truncate" :title="entry.rel_path">{{ entry.name }}</span>
            </div>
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

      <div class="space-y-4">
        <div>
          <label class="mb-1.5 flex items-center gap-1 text-xs font-medium text-slate-700 dark:text-slate-300">
            <Tag class="h-3.5 w-3.5 text-slate-400" />
            短标签
            <span class="font-normal text-slate-400">（不修改真实文件名）</span>
          </label>
          <input
            v-model="tagText"
            type="text"
            maxlength="24"
            placeholder="选择预设或输入自定义短标签..."
            class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
          />
          <div class="mt-2 flex flex-wrap gap-1.5">
            <button
              v-for="preset in FILE_NOTE_TAG_PRESETS"
              :key="preset"
              type="button"
              :class="[
                'rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-all',
                tagText.trim() === preset
                  ? `${getFileTagClass(preset)} ring-2 ring-blue-400/40`
                  : 'border-slate-200 bg-slate-50 text-slate-600 hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300',
              ]"
              @click="togglePresetTag(preset)"
            >
              {{ preset }}
            </button>
          </div>
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
            备注说明
          </label>
          <textarea
            v-model="noteText"
            rows="4"
            autofocus
            placeholder="如：CGCS2000 坐标系，已确认用于 12 月评审..."
            class="w-full resize-none rounded-md border border-slate-200 bg-white px-3 py-2 text-xs leading-relaxed text-slate-900 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            @keydown="handleKeydown"
          />
          <p class="mt-1 text-[10px] text-slate-400">
            备注独立存储在本地 SQLite，Ctrl + Enter 快速保存
          </p>
        </div>
      </div>

      <div class="mt-5 flex items-center justify-between gap-2">
        <button
          v-if="hasExisting"
          type="button"
          class="inline-flex items-center gap-1 rounded-md px-2 py-1.5 text-xs text-rose-600 hover:bg-rose-50 dark:text-rose-400 dark:hover:bg-rose-950/40"
          @click="clearAll"
        >
          <Trash2 class="h-3.5 w-3.5" />
          清除备注
        </button>
        <div v-else />

        <div class="flex items-center gap-2">
          <button
            type="button"
            class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
            @click="emit('close')"
          >
            取消
          </button>
          <button
            type="submit"
            class="rounded-md bg-blue-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
          >
            保存
          </button>
        </div>
      </div>
    </form>
  </div>
</template>
