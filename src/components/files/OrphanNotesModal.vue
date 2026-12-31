<script setup lang="ts">
import { AlertTriangle, Trash2, X } from 'lucide-vue-next'
import { getFileTagClass, MODULE_META, type FileNoteItem } from '@/types'

defineProps<{
  open: boolean
  orphans: FileNoteItem[]
  cleaning?: boolean
}>()

const emit = defineEmits<{
  close: []
  cleanup: []
}>()

function formatTime(iso: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  const y = d.getFullYear()
  const m = String(d.getMonth() + 1).padStart(2, '0')
  const day = String(d.getDate()).padStart(2, '0')
  const h = String(d.getHours()).padStart(2, '0')
  const min = String(d.getMinutes()).padStart(2, '0')
  return `${y}-${m}-${day} ${h}:${min}`
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
    @click.self="emit('close')"
  >
    <div
      class="flex max-h-[80vh] w-full max-w-lg flex-col rounded-xl border border-slate-200 bg-white shadow-xl dark:border-slate-700 dark:bg-slate-900"
    >
      <div class="flex items-start justify-between border-b border-slate-100 px-5 py-4 dark:border-slate-800">
        <div class="flex items-center gap-2.5">
          <div
            class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-amber-50 text-amber-600 dark:bg-amber-950/70 dark:text-amber-300"
          >
            <AlertTriangle class="h-4 w-4" />
          </div>
          <div>
            <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
              失效备注（{{ orphans.length }} 条）
            </h3>
            <p class="text-[11px] text-slate-400">
              以下路径在磁盘上已不存在（可能已在资源管理器中被移动、重命名或删除）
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

      <div class="flex-1 overflow-y-auto px-5 py-3">
        <div v-if="orphans.length === 0" class="py-10 text-center text-xs text-slate-400">
          当前没有失效备注
        </div>
        <ul v-else class="space-y-2">
          <li
            v-for="item in orphans"
            :key="`${item.module_key}:${item.rel_path}`"
            class="rounded-lg border border-slate-200 bg-slate-50/70 px-3 py-2.5 dark:border-slate-800 dark:bg-slate-800/50"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex min-w-0 items-center gap-1.5">
                <span
                  class="shrink-0 rounded bg-slate-200/80 px-1.5 py-0.5 text-[10px] font-medium text-slate-600 dark:bg-slate-700 dark:text-slate-300"
                >
                  {{ MODULE_META[item.module_key]?.label ?? item.module_key }}
                </span>
                <span
                  class="truncate font-mono text-[11px] text-slate-700 dark:text-slate-200"
                  :title="item.rel_path"
                >
                  {{ item.rel_path }}
                </span>
              </div>
              <span
                v-if="item.tag"
                :class="['shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-medium', getFileTagClass(item.tag)]"
              >
                {{ item.tag }}
              </span>
            </div>
            <p
              v-if="item.note"
              class="mt-1.5 line-clamp-2 text-[11px] leading-relaxed text-slate-500 dark:text-slate-400"
            >
              {{ item.note }}
            </p>
            <div class="mt-1 text-[10px] text-slate-400">
              更新于 {{ formatTime(item.updated_at) }}
            </div>
          </li>
        </ul>
      </div>

      <div class="flex items-center justify-end gap-2 border-t border-slate-100 px-5 py-3.5 dark:border-slate-800">
        <button
          type="button"
          class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          暂时保留
        </button>
        <button
          type="button"
          :disabled="orphans.length === 0 || cleaning"
          class="inline-flex items-center gap-1 rounded-md bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-700 disabled:opacity-50"
          @click="emit('cleanup')"
        >
          <Trash2 class="h-3.5 w-3.5" />
          {{ cleaning ? '清理中...' : `清理全部 (${orphans.length})` }}
        </button>
      </div>
    </div>
  </div>
</template>
