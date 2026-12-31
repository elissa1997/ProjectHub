<script setup lang="ts">
import { computed } from 'vue'
import { FolderPlus, Pin, Plus, Search, Settings } from 'lucide-vue-next'
import { useAppStore } from '@/stores/app'
import type { ProjectStatus } from '@/types'
import { cn } from '@/lib/utils'

const store = useAppStore()

const statusCounts = computed(() => {
  const counts: Record<ProjectStatus | 'all', number> = {
    all: store.projects.length,
    active: 0,
    paused: 0,
    archived: 0,
  }
  for (const p of store.projects) {
    if (p.status === 'active') counts.active++
    else if (p.status === 'paused') counts.paused++
    else if (p.status === 'archived') counts.archived++
  }
  return counts
})

const statusTabs: Array<{ value: ProjectStatus | 'all'; label: string }> = [
  { value: 'all', label: '全部' },
  { value: 'active', label: '进行中' },
  { value: 'paused', label: '暂停' },
  { value: 'archived', label: '归档' },
]

function handleNewProject() {
  if (!store.workspace) {
    store.openSettings()
    store.showToast('请先选择并初始化工作目录', 'info')
    return
  }
  store.showNewProjectModal = true
}
</script>

<template>
  <aside
    class="flex h-full w-64 shrink-0 flex-col border-r border-slate-200 bg-white select-none dark:border-slate-800 dark:bg-slate-900"
  >
    <!-- Brand -->
    <div class="flex items-center gap-2.5 px-4 pt-4 pb-3">
      <div
        class="flex h-8 w-8 items-center justify-center rounded-lg bg-blue-600 text-white shadow-sm"
      >
        <FolderPlus class="h-4 w-4" />
      </div>
      <div class="min-w-0">
        <div class="truncate text-sm font-semibold text-slate-900 dark:text-slate-100">
          ProjectHub
        </div>
        <div class="truncate text-[11px] text-slate-400">个人单机项目管理</div>
      </div>
    </div>

    <!-- Global search trigger -->
    <div class="px-3 pb-1.5">
      <button
        type="button"
        class="flex w-full items-center justify-between rounded-md border border-slate-200 bg-slate-50 px-2.5 py-1.5 text-xs text-slate-500 transition-colors hover:border-blue-300 hover:bg-blue-50/40 hover:text-blue-700 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400 dark:hover:border-blue-700 dark:hover:text-blue-300"
        @click="store.showGlobalSearch = true"
      >
        <span class="inline-flex items-center gap-1.5">
          <Search class="h-3.5 w-3.5" />
          全局搜索...
        </span>
        <kbd
          class="rounded border border-slate-200 bg-white px-1 py-0 text-[10px] font-medium text-slate-400 dark:border-slate-600 dark:bg-slate-900"
        >
          Ctrl+K
        </kbd>
      </button>
    </div>

    <!-- Search -->
    <div class="px-3 pb-2">
      <div class="relative">
        <Search
          class="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-400"
        />
        <input
          v-model="store.searchQuery"
          type="text"
          placeholder="筛选项目..."
          class="w-full rounded-md border border-slate-200 bg-slate-50 py-1.5 pr-2.5 pl-8 text-xs text-slate-800 placeholder:text-slate-400 focus:border-blue-500 focus:bg-white focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:focus:bg-slate-800"
        />
      </div>
    </div>

    <!-- Status filter -->
    <div class="grid grid-cols-4 gap-1 px-3 pb-3">
      <button
        v-for="tab in statusTabs"
        :key="tab.value"
        type="button"
        :class="
          cn(
            'flex flex-col items-center rounded-md py-1 text-[10px] font-medium transition-colors',
            store.statusFilter === tab.value
              ? 'bg-blue-50 text-blue-700 dark:bg-blue-950/60 dark:text-blue-300'
              : 'text-slate-500 hover:bg-slate-100 hover:text-slate-700 dark:text-slate-400 dark:hover:bg-slate-800',
          )
        "
        @click="store.statusFilter = tab.value"
      >
        <span>{{ tab.label }}</span>
        <span
          :class="
            cn(
              'text-[9px] font-normal tabular-nums',
              store.statusFilter === tab.value ? 'opacity-80' : 'text-slate-400',
            )
          "
        >
          {{ statusCounts[tab.value] }}
        </span>
      </button>
    </div>

    <!-- Project list -->
    <div class="flex-1 overflow-y-auto px-2">
      <div
        v-if="!store.workspace"
        class="mx-1 mt-4 rounded-lg border border-dashed border-slate-200 bg-slate-50/70 p-3 text-center text-xs text-slate-500 dark:border-slate-700 dark:bg-slate-800/50 dark:text-slate-400"
      >
        请先在「全局设置」中<br />选择工作目录
      </div>

      <div
        v-else-if="store.filteredProjects.length === 0"
        class="mx-1 mt-4 rounded-lg border border-dashed border-slate-200 p-3 text-center text-xs text-slate-400 dark:border-slate-700"
      >
        暂无匹配项目
      </div>

      <div v-else class="space-y-0.5">
        <button
          v-for="project in store.filteredProjects"
          :key="project.id"
          type="button"
          :class="
            cn(
              'flex w-full items-start gap-2.5 rounded-lg px-2.5 py-2 text-left transition-colors',
              store.activePage === 'workspace' &&
                store.activeProjectId === project.id
                ? 'bg-blue-50 text-blue-900 dark:bg-blue-950/50 dark:text-blue-200'
                : 'text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-800',
            )
          "
          @click="store.selectProject(project.id)"
        >
          <span
            :class="
              cn(
                'mt-1.5 h-2 w-2 shrink-0 rounded-full',
                project.status === 'active'
                  ? 'bg-emerald-500'
                  : project.status === 'paused'
                    ? 'bg-amber-400'
                    : 'bg-slate-300 dark:bg-slate-600',
              )
            "
          />
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-1">
              <span class="truncate text-xs font-medium">{{ project.name }}</span>
              <Pin
                v-if="project.is_pinned"
                class="h-3 w-3 shrink-0 text-amber-500"
              />
            </div>
            <div class="flex items-center gap-1.5">
              <span class="truncate text-[11px] text-slate-400">
                {{
                  project.description ||
                  (project.project_type === 'software' ? '软件开发' : '普通项目')
                }}
              </span>
            </div>
            <div
              v-if="project.tags && project.tags.length"
              class="mt-1 flex flex-wrap gap-1"
            >
              <span
                v-for="tag in project.tags.slice(0, 3)"
                :key="tag"
                class="rounded bg-indigo-50 px-1.5 py-px text-[10px] font-medium text-indigo-700 dark:bg-indigo-950/60 dark:text-indigo-300"
              >
                {{ tag }}
              </span>
              <span
                v-if="project.tags.length > 3"
                class="text-[10px] text-slate-400"
              >
                +{{ project.tags.length - 3 }}
              </span>
            </div>
          </div>
        </button>
      </div>
    </div>

    <!-- Bottom actions -->
    <div class="space-y-1 border-t border-slate-200 p-3 dark:border-slate-800">
      <button
        type="button"
        class="flex w-full items-center justify-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white shadow-sm transition-colors hover:bg-blue-700"
        @click="handleNewProject"
      >
        <Plus class="h-3.5 w-3.5" />
        新建项目
      </button>
      <button
        type="button"
        :class="
          cn(
            'flex w-full items-center justify-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors',
            store.activePage === 'settings'
              ? 'bg-slate-200/80 text-slate-900 dark:bg-slate-700 dark:text-slate-100'
              : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800',
          )
        "
        @click="store.openSettings()"
      >
        <Settings class="h-3.5 w-3.5" />
        全局设置
      </button>
    </div>
  </aside>
</template>
