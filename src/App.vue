<script setup lang="ts">
import { computed, onMounted } from 'vue'
import ModuleTabs from '@/components/layout/ModuleTabs.vue'
import ProjectHeader from '@/components/layout/ProjectHeader.vue'
import Sidebar from '@/components/layout/Sidebar.vue'
import GlobalSearchModal from '@/components/GlobalSearchModal.vue'
import NewProjectModal from '@/components/ProjectModal.vue'
import ProjectSettingsModal from '@/components/ProjectSettingsModal.vue'
import { useAppStore } from '@/stores/app'
import { MODULE_META, type FileModuleKey } from '@/types'
import CodeView from '@/views/CodeView.vue'
import FileModuleView from '@/views/FileModuleView.vue'
import SettingsView from '@/views/SettingsView.vue'
import TasksView from '@/views/TasksView.vue'
import WelcomeView from '@/views/WelcomeView.vue'

const store = useAppStore()

const isFileModule = computed(
  () => MODULE_META[store.activeModule].isFileModule,
)

onMounted(() => {
  store.applyTheme()
  void store.restoreWorkspaceIfSaved()
})
</script>

<template>
  <div
    class="flex h-screen w-screen overflow-hidden bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100"
  >
    <Sidebar />

    <main class="flex min-w-0 flex-1 flex-col overflow-hidden">
      <SettingsView v-if="store.activePage === 'settings'" />

      <template v-else-if="store.activeProject">
        <ProjectHeader :project="store.activeProject" />
        <ModuleTabs />
        <div class="min-h-0 flex-1 overflow-hidden">
          <CodeView v-if="store.activeModule === 'code'" />
          <TasksView v-else-if="store.activeModule === 'tasks'" />
          <FileModuleView
            v-else-if="isFileModule"
            :module-key="store.activeModule as FileModuleKey"
          />
        </div>
      </template>

      <WelcomeView v-else />
    </main>

    <NewProjectModal />
    <ProjectSettingsModal />
    <GlobalSearchModal />

    <!-- Global toast -->
    <Transition
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="translate-y-2 opacity-0"
      leave-active-class="transition duration-150 ease-in"
      leave-to-class="translate-y-2 opacity-0"
    >
      <div
        v-if="store.toastMessage"
        :class="[
          'fixed right-5 bottom-5 z-[60] rounded-lg px-4 py-2 text-xs font-medium shadow-lg',
          store.toastMessage.type === 'error'
            ? 'bg-rose-600 text-white'
            : store.toastMessage.type === 'success'
              ? 'bg-emerald-600 text-white'
              : 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900',
        ]"
      >
        {{ store.toastMessage.text }}
      </div>
    </Transition>
  </div>
</template>
