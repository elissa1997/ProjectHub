<script setup lang="ts">
import {
  CheckSquare,
  Code2,
  FolderArchive,
  MessageSquareMore,
  Palette,
  Send,
} from 'lucide-vue-next'
import { ref, type Component } from 'vue'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import { MODULE_META, type ModuleKey } from '@/types'
import { cn } from '@/lib/utils'

const store = useAppStore()
const hoverModule = ref<ModuleKey | null>(null)

const iconMap: Record<ModuleKey, Component> = {
  code: Code2,
  reference: FolderArchive,
  ui_design: Palette,
  feedback: MessageSquareMore,
  delivery: Send,
  tasks: CheckSquare,
}

function canDropOn(key: ModuleKey): boolean {
  const drag = store.draggingFiles
  if (!drag) return false
  return MODULE_META[key].isFileModule && key !== drag.sourceModuleKey
}

function onTabDragOver(event: DragEvent, key: ModuleKey) {
  if (!canDropOn(key)) return
  event.preventDefault()
  if (event.dataTransfer) {
    event.dataTransfer.dropEffect = 'move'
  }
  hoverModule.value = key
}

function onTabDragLeave(key: ModuleKey) {
  if (hoverModule.value === key) {
    hoverModule.value = null
  }
}

async function onTabDrop(event: DragEvent, key: ModuleKey) {
  hoverModule.value = null
  const drag = store.draggingFiles
  if (!canDropOn(key) || !drag) return
  event.preventDefault()
  store.draggingFiles = null

  try {
    const raw = event.dataTransfer?.getData('application/x-projecthub-paths')
    const sources: string[] = raw ? JSON.parse(raw) : drag.paths
    if (!sources.length) return
    const destDir = await api.getModulePath(drag.projectId, key)
    await api.moveItems(sources, destDir, 'rename')
    store.fileRefreshTick++
    store.showToast(
      `已移动 ${sources.length} 项到「${MODULE_META[key].label}」`,
      'success',
    )
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}
</script>

<template>
  <nav
    class="flex h-11 shrink-0 items-center gap-1 border-b border-slate-200 bg-white px-4 dark:border-slate-800 dark:bg-slate-900"
  >
    <button
      v-for="key in store.enabledModules"
      :key="key"
      type="button"
      :class="
        cn(
          'relative flex h-full items-center gap-1.5 rounded-t-md px-3 text-xs font-medium transition-all',
          store.activeModule === key
            ? 'text-blue-600 dark:text-blue-400'
            : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200',
          canDropOn(key) &&
            hoverModule === key &&
            'bg-blue-50 text-blue-700 ring-2 ring-inset ring-blue-500/70 dark:bg-blue-950/70 dark:text-blue-200',
          canDropOn(key) &&
            hoverModule !== key &&
            'ring-1 ring-inset ring-dashed ring-blue-300/80 dark:ring-blue-700/70',
        )
      "
      @click="store.activeModule = key"
      @dragover="onTabDragOver($event, key)"
      @dragleave="onTabDragLeave(key)"
      @drop="onTabDrop($event, key)"
    >
      <component :is="iconMap[key]" class="h-3.5 w-3.5" />
      {{ MODULE_META[key].label }}
      <span
        v-if="canDropOn(key) && hoverModule === key"
        class="ml-0.5 text-[10px] font-normal opacity-80"
      >
        (移至此处)
      </span>
      <span
        v-if="store.activeModule === key"
        class="absolute right-2 bottom-0 left-2 h-0.5 rounded-full bg-blue-600 dark:bg-blue-400"
      />
    </button>
  </nav>
</template>
