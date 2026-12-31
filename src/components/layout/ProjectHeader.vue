<script setup lang="ts">
import { FolderOpen, SlidersHorizontal } from 'lucide-vue-next'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import type { Project } from '@/types'

const props = defineProps<{
  project: Project
}>()

const store = useAppStore()

const typeLabel: Record<string, string> = {
  software: '软件开发',
  general: '普通项目',
}

const statusLabel: Record<string, string> = {
  active: '进行中',
  paused: '已暂停',
  archived: '已归档',
}

const statusClass: Record<string, string> = {
  active: 'bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300',
  paused: 'bg-amber-50 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300',
  archived: 'bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400',
}

async function handleOpenDir() {
  try {
    await api.openProjectDir(props.project.id)
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}
</script>

<template>
  <header
    class="flex h-14 shrink-0 items-center justify-between border-b border-slate-200 bg-white px-5 dark:border-slate-800 dark:bg-slate-900"
  >
    <div class="flex min-w-0 items-center gap-2.5">
      <h1 class="truncate text-base font-semibold text-slate-900 dark:text-slate-100">
        {{ project.name }}
      </h1>
      <span
        class="shrink-0 rounded-full bg-slate-100 px-2 py-0.5 text-[11px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300"
      >
        {{ typeLabel[project.project_type] ?? project.project_type }}
      </span>
      <span
        :class="[
          'shrink-0 rounded-full px-2 py-0.5 text-[11px] font-medium',
          statusClass[project.status] ?? statusClass.active,
        ]"
      >
        {{ statusLabel[project.status] ?? project.status }}
      </span>
      <span
        v-for="tag in project.tags"
        :key="tag"
        class="shrink-0 rounded-full bg-indigo-50 px-2 py-0.5 text-[11px] font-medium text-indigo-700 dark:bg-indigo-950/70 dark:text-indigo-300"
      >
        {{ tag }}
      </span>
    </div>

    <div class="flex shrink-0 items-center gap-2">
      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
        @click="store.showProjectSettingsModal = true"
      >
        <SlidersHorizontal class="h-3.5 w-3.5" />
        项目设置
      </button>
      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
        @click="handleOpenDir"
      >
        <FolderOpen class="h-3.5 w-3.5" />
        打开目录
      </button>
    </div>
  </header>
</template>
