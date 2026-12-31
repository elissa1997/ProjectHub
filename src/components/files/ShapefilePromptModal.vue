<script setup lang="ts">
import { Layers, Trash2, PencilLine, X } from 'lucide-vue-next'
import { computed } from 'vue'

const props = defineProps<{
  open: boolean
  mode: 'rename' | 'trash'
  mainName: string
  newMainName?: string
  companionNames: string[]
}>()

const emit = defineEmits<{
  cancel: []
  onlyMain: []
  withCompanions: []
}>()

function basenameWithPreview(oldName: string): string {
  if (props.mode !== 'rename' || !props.newMainName) return oldName
  const newStem = props.newMainName.toLowerCase().endsWith('.shp')
    ? props.newMainName.slice(0, -4)
    : props.newMainName.replace(/\.[^.]+$/, '')
  if (oldName.toLowerCase().endsWith('.shp.xml')) {
    return `${newStem}${oldName.slice(-8)}`
  }
  const dotIdx = oldName.lastIndexOf('.')
  if (dotIdx > 0) {
    return `${newStem}${oldName.slice(dotIdx)}`
  }
  return oldName
}

const totalCount = computed(() => props.companionNames.length + 1)
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-[60] flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
    @click.self="emit('cancel')"
  >
    <div
      class="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900"
    >
      <div class="mb-3 flex items-start justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <div
            :class="[
              'flex h-8 w-8 shrink-0 items-center justify-center rounded-lg',
              mode === 'trash'
                ? 'bg-rose-50 text-rose-600 dark:bg-rose-950/70 dark:text-rose-300'
                : 'bg-teal-50 text-teal-600 dark:bg-teal-950/70 dark:text-teal-300',
            ]"
          >
            <Layers class="h-4 w-4" />
          </div>
          <div>
            <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
              检测到 Shapefile 伴生文件
            </h3>
            <p class="text-[11px] text-slate-400">
              {{
                mode === 'trash'
                  ? '同步处理可避免 GIS 矢量数据被误拆坏'
                  : '是否同步重命名以下同名伴生文件？'
              }}
            </p>
          </div>
        </div>
        <button
          type="button"
          class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-600 dark:hover:bg-slate-800"
          @click="emit('cancel')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <div
        class="max-h-48 overflow-y-auto rounded-lg border border-slate-200 bg-slate-50 p-2.5 text-[11px] dark:border-slate-700 dark:bg-slate-800/60"
      >
        <div class="mb-1.5 flex items-center justify-between gap-2 font-medium text-slate-800 dark:text-slate-100">
          <span class="truncate font-mono">{{ mainName }}</span>
          <span v-if="mode === 'rename' && newMainName" class="shrink-0 font-mono text-teal-600 dark:text-teal-400">
            → {{ newMainName }}
          </span>
        </div>
        <div class="space-y-1 border-t border-slate-200 pt-1.5 dark:border-slate-700">
          <div
            v-for="name in companionNames"
            :key="name"
            class="flex items-center justify-between gap-2 text-slate-500 dark:text-slate-400"
          >
            <span class="truncate font-mono">{{ name }}</span>
            <span v-if="mode === 'rename' && newMainName" class="shrink-0 font-mono text-teal-600 dark:text-teal-400">
              → {{ basenameWithPreview(name) }}
            </span>
          </div>
        </div>
      </div>

      <div class="mt-4 flex flex-wrap items-center justify-end gap-2">
        <button
          type="button"
          class="rounded-md border border-slate-200 px-2.5 py-1.5 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
          @click="emit('cancel')"
        >
          取消
        </button>
        <button
          type="button"
          class="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
          @click="emit('onlyMain')"
        >
          仅{{ mode === 'trash' ? '删除' : '重命名' }}主文件
        </button>
        <button
          type="button"
          :class="[
            'inline-flex items-center gap-1 rounded-md px-3 py-1.5 text-xs font-medium text-white',
            mode === 'trash'
              ? 'bg-rose-600 hover:bg-rose-700'
              : 'bg-teal-600 hover:bg-teal-700',
          ]"
          @click="emit('withCompanions')"
        >
          <Trash2 v-if="mode === 'trash'" class="h-3.5 w-3.5" />
          <PencilLine v-else class="h-3.5 w-3.5" />
          同步{{ mode === 'trash' ? '删除' : '重命名' }}全部 ({{ totalCount }})
        </button>
      </div>
    </div>
  </div>
</template>
