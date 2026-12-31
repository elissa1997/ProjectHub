<script setup lang="ts">
import { FolderPlus, Plus, Settings } from 'lucide-vue-next'
import { useAppStore } from '@/stores/app'

const store = useAppStore()
</script>

<template>
  <div
    class="flex h-full flex-col items-center justify-center bg-slate-50 p-8 text-center dark:bg-slate-950"
  >
    <div
      class="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl bg-blue-50 text-blue-600 dark:bg-blue-950/60 dark:text-blue-400"
    >
      <FolderPlus class="h-7 w-7" />
    </div>

    <template v-if="!store.workspace">
      <h2 class="text-lg font-semibold text-slate-900 dark:text-slate-100">
        欢迎使用 ProjectHub
      </h2>
      <p class="mt-2 max-w-md text-sm text-slate-600 dark:text-slate-300">
        纯单机、离线、零账号的个人项目管理桌面工具。请先在「全局设置」中选择一个本地工作目录（会自动创建
        <code
          class="rounded bg-slate-200/70 px-1.5 py-0.5 text-xs text-slate-800 dark:bg-slate-800 dark:text-slate-200"
          >.projecthub/workspace.db</code
        >
        ）。
      </p>
      <button
        type="button"
        class="mt-5 inline-flex items-center gap-2 rounded-lg bg-blue-600 px-4 py-2 text-sm font-medium text-white shadow-sm transition-colors hover:bg-blue-700"
        @click="store.openSettings()"
      >
        <Settings class="h-4 w-4" />
        前往全局设置
      </button>
    </template>

    <template v-else>
      <h2 class="text-lg font-semibold text-slate-900 dark:text-slate-100">
        工作区已就绪
      </h2>
      <p class="mt-2 max-w-md text-sm text-slate-600 dark:text-slate-300">
        当前工作目录：<code
          class="rounded bg-slate-200/70 px-1.5 py-0.5 text-xs text-slate-800 dark:bg-slate-800 dark:text-slate-200"
          >{{ store.workspace.root }}</code
        >
      </p>
      <p class="mt-1.5 text-xs text-slate-500 dark:text-slate-400">
        在左侧选择项目，或点击「新建项目」开始管理代码、资料与任务。
      </p>
      <button
        type="button"
        class="mt-5 inline-flex items-center gap-1.5 rounded-lg bg-blue-600 px-4 py-2 text-sm font-medium text-white shadow-sm transition-colors hover:bg-blue-700"
        @click="store.showNewProjectModal = true"
      >
        <Plus class="h-4 w-4" />
        新建项目
      </button>
    </template>
  </div>
</template>
