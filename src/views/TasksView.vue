<script setup lang="ts">
import {
  AlertCircle,
  Calendar,
  Columns3,
  ExternalLink,
  File,
  Folder,
  Link2,
  ListTodo,
  Plus,
  Trash2,
  X,
} from 'lucide-vue-next'
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { VueDraggable } from 'vue-draggable-plus'
import ProjectFilePickerModal from '@/components/tasks/ProjectFilePickerModal.vue'
import { Checkbox } from '@/components/ui/checkbox'
import { Select } from '@/components/ui/select'
import { api } from '@/lib/tauri'
import { useAppStore } from '@/stores/app'
import { cn } from '@/lib/utils'
import {
  MODULE_META,
  type FileModuleKey,
  type ModuleEntryCheck,
  type TaskItem,
  type TaskPriority,
  type TaskStatus,
} from '@/types'

const store = useAppStore()

const viewMode = ref<'todo' | 'kanban'>('kanban')
const filter = ref<'all' | 'open' | 'high' | 'overdue'>('all')
const tasks = ref<TaskItem[]>([])
const linkStatusMap = ref<Record<string, ModuleEntryCheck>>({})

function linkBasename(relPath: string): string {
  const parts = relPath.split('/').filter(Boolean)
  return parts[parts.length - 1] ?? relPath
}

function getLinkStatus(task: TaskItem): ModuleEntryCheck | undefined {
  if (!task.linked_module || !task.linked_rel_path) return undefined
  return linkStatusMap.value[`${task.linked_module}:${task.linked_rel_path}`]
}

function isLinkBroken(task: TaskItem): boolean {
  const s = getLinkStatus(task)
  return !!s && !s.exists
}

function isLinkDir(task: TaskItem): boolean {
  return !!getLinkStatus(task)?.is_dir
}

async function checkAllLinks(list: TaskItem[]) {
  const pid = store.activeProjectId
  if (!pid) {
    linkStatusMap.value = {}
    return
  }
  const seen = new Map<string, { moduleKey: FileModuleKey; relPath: string }>()
  for (const t of list) {
    if (!t.linked_module || !t.linked_rel_path) continue
    if (!MODULE_META[t.linked_module]?.isFileModule) continue
    const key = `${t.linked_module}:${t.linked_rel_path}`
    if (!seen.has(key)) {
      seen.set(key, {
        moduleKey: t.linked_module as FileModuleKey,
        relPath: t.linked_rel_path,
      })
    }
  }
  const next: Record<string, ModuleEntryCheck> = {}
  await Promise.all(
    [...seen.entries()].map(async ([key, item]) => {
      try {
        next[key] = await api.checkModuleEntry(pid, item.moduleKey, item.relPath)
      } catch {
        next[key] = { exists: false, is_dir: false, abs_path: '' }
      }
    }),
  )
  linkStatusMap.value = next
}

async function handleJumpTaskLink(task: TaskItem) {
  if (!task.linked_module || !task.linked_rel_path) return
  await store.jumpToLinkedFile(task.linked_module, task.linked_rel_path)
}

const columns: Array<{ key: TaskStatus; label: string }> = [
  { key: 'todo', label: '待办' },
  { key: 'in_progress', label: '进行中' },
  { key: 'review', label: '待确认' },
  { key: 'done', label: '已完成' },
]

const statusSelectOptions = columns.map((c) => ({
  value: c.key,
  label: c.label,
}))

const prioritySelectOptions = [
  { value: 'low', label: '低' },
  { value: 'medium', label: '中' },
  { value: 'high', label: '高' },
]

const columnLists = reactive<Record<TaskStatus, TaskItem[]>>({
  todo: [],
  in_progress: [],
  review: [],
  done: [],
})

const todayStr = () => new Date().toISOString().slice(0, 10)

const isOverdue = (t: TaskItem) =>
  !!t.due_date && t.status !== 'done' && t.due_date < todayStr()

const filteredTasks = computed(() =>
  tasks.value.filter((t) => {
    if (filter.value === 'open') return t.status !== 'done'
    if (filter.value === 'high') return t.priority === 'high'
    if (filter.value === 'overdue') return isOverdue(t)
    return true
  }),
)

function syncColumnLists() {
  for (const col of columns) {
    columnLists[col.key] = filteredTasks.value
      .filter((t) => t.status === col.key)
      .sort((a, b) => a.sort_order - b.sort_order)
  }
}

async function loadTasks() {
  const pid = store.activeProjectId
  if (!pid) return
  try {
    tasks.value = await api.listTasks(pid)
    syncColumnLists()
    void checkAllLinks(tasks.value)
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function onDragEnd() {
  const updates: Array<{ id: string; status: string; sort_order: number }> = []
  for (const col of columns) {
    columnLists[col.key].forEach((item, idx) => {
      item.status = col.key
      item.sort_order = (idx + 1) * 100
      updates.push({
        id: item.id,
        status: col.key,
        sort_order: item.sort_order,
      })
    })
  }
  try {
    await api.reorderTasks(updates)
  } catch (err) {
    store.showToast(String(err), 'error')
    await loadTasks()
  }
}

// Task modal
const modalOpen = ref(false)
const filePickerOpen = ref(false)
const editingId = ref<string | null>(null)
const form = reactive<{
  title: string
  description: string
  status: TaskStatus
  priority: TaskPriority
  due_date: string
  linked_module: FileModuleKey | null
  linked_rel_path: string | null
}>({
  title: '',
  description: '',
  status: 'todo',
  priority: 'medium',
  due_date: '',
  linked_module: null,
  linked_rel_path: null,
})

function openCreate(status: TaskStatus = 'todo') {
  editingId.value = null
  form.title = ''
  form.description = ''
  form.status = status
  form.priority = 'medium'
  form.due_date = ''
  form.linked_module = null
  form.linked_rel_path = null
  modalOpen.value = true
}

function openEdit(task: TaskItem) {
  editingId.value = task.id
  form.title = task.title
  form.description = task.description ?? ''
  form.status = task.status
  form.priority = task.priority
  form.due_date = task.due_date ?? ''
  form.linked_module =
    task.linked_module && MODULE_META[task.linked_module]?.isFileModule
      ? (task.linked_module as FileModuleKey)
      : null
  form.linked_rel_path = form.linked_module ? task.linked_rel_path : null
  modalOpen.value = true
}

function onPickLinkedFile(payload: { moduleKey: FileModuleKey; relPath: string }) {
  form.linked_module = payload.moduleKey
  form.linked_rel_path = payload.relPath
  filePickerOpen.value = false
}

function clearLinkedFile() {
  form.linked_module = null
  form.linked_rel_path = null
}

async function jumpFromModal() {
  if (!form.linked_module || !form.linked_rel_path) return
  const ok = await store.jumpToLinkedFile(form.linked_module, form.linked_rel_path)
  if (ok) modalOpen.value = false
}

async function saveTask() {
  if (!form.title.trim() || !store.activeProjectId) return
  try {
    if (editingId.value) {
      await api.updateTask(editingId.value, {
        title: form.title.trim(),
        description: form.description.trim() || null,
        status: form.status,
        priority: form.priority,
        due_date: form.due_date || null,
        linked_module: form.linked_module,
        linked_rel_path: form.linked_rel_path,
      })
    } else {
      await api.createTask({
        project_id: store.activeProjectId,
        title: form.title.trim(),
        description: form.description.trim() || null,
        status: form.status,
        priority: form.priority,
        due_date: form.due_date || null,
        linked_module: form.linked_module,
        linked_rel_path: form.linked_rel_path,
      })
    }
    modalOpen.value = false
    await loadTasks()
  } catch (err) {
    store.showToast(String(err), 'error')
  }
}

async function toggleDone(task: TaskItem) {
  const nextStatus: TaskStatus = task.status === 'done' ? 'todo' : 'done'
  await api.updateTask(task.id, { status: nextStatus })
  await loadTasks()
}

async function removeTask(id: string) {
  await api.deleteTask(id)
  modalOpen.value = false
  await loadTasks()
}

const priorityLabel: Record<TaskPriority, string> = {
  low: '低',
  medium: '中',
  high: '高',
}

const priorityClass: Record<TaskPriority, string> = {
  low: 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300',
  medium: 'bg-blue-50 text-blue-700 dark:bg-blue-950/60 dark:text-blue-300',
  high: 'bg-rose-50 text-rose-700 dark:bg-rose-950/60 dark:text-rose-300',
}

watch(
  () => store.activeProjectId,
  () => void loadTasks(),
)

watch(filter, () => syncColumnLists())

onMounted(() => {
  void loadTasks()
})
</script>

<template>
  <div class="flex h-full flex-col bg-slate-50 p-5 dark:bg-slate-950">
    <!-- Top bar -->
    <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-3">
        <div
          class="inline-flex rounded-lg border border-slate-200 bg-white p-0.5 dark:border-slate-700 dark:bg-slate-900"
        >
          <button
            type="button"
            :class="
              cn(
                'inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors',
                viewMode === 'todo'
                  ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900'
                  : 'text-slate-600 hover:text-slate-900 dark:text-slate-300',
              )
            "
            @click="viewMode = 'todo'"
          >
            <ListTodo class="h-3.5 w-3.5" />
            Todo 列表
          </button>
          <button
            type="button"
            :class="
              cn(
                'inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors',
                viewMode === 'kanban'
                  ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900'
                  : 'text-slate-600 hover:text-slate-900 dark:text-slate-300',
              )
            "
            @click="viewMode = 'kanban'"
          >
            <Columns3 class="h-3.5 w-3.5" />
            看板视图
          </button>
        </div>

        <div class="flex items-center gap-1 text-xs">
          <button
            v-for="item in [
              { k: 'all', l: '全部' },
              { k: 'open', l: '未完成' },
              { k: 'high', l: '高优' },
              { k: 'overdue', l: '逾期' },
            ]"
            :key="item.k"
            type="button"
            :class="[
              'rounded-md px-2 py-1',
              filter === item.k
                ? 'bg-blue-50 font-medium text-blue-700 dark:bg-blue-950/60 dark:text-blue-300'
                : 'text-slate-500 hover:bg-slate-200/60 dark:text-slate-400 dark:hover:bg-slate-800',
            ]"
            @click="filter = item.k as typeof filter"
          >
            {{ item.l }}
          </button>
        </div>
      </div>

      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
        @click="openCreate('todo')"
      >
        <Plus class="h-3.5 w-3.5" />
        新建任务
      </button>
    </div>

    <!-- Kanban view -->
    <div
      v-if="viewMode === 'kanban'"
      class="grid flex-1 grid-cols-4 gap-3 overflow-hidden"
    >
      <div
        v-for="col in columns"
        :key="col.key"
        class="flex min-h-0 flex-col rounded-xl border border-slate-200 bg-slate-100/70 p-3 dark:border-slate-800 dark:bg-slate-900/60"
      >
        <div class="mb-2.5 flex items-center justify-between">
          <div class="flex items-center gap-1.5">
            <span class="text-xs font-semibold text-slate-700 dark:text-slate-200">{{
              col.label
            }}</span>
            <span
              class="rounded-full bg-white px-1.5 py-0.5 text-[10px] font-medium text-slate-500 dark:bg-slate-800 dark:text-slate-400"
            >
              {{ columnLists[col.key].length }}
            </span>
          </div>
          <button
            type="button"
            class="rounded p-0.5 text-slate-400 hover:bg-white hover:text-slate-700 dark:hover:bg-slate-800"
            @click="openCreate(col.key)"
          >
            <Plus class="h-3.5 w-3.5" />
          </button>
        </div>

        <VueDraggable
          v-model="columnLists[col.key]"
          group="tasks"
          :animation="150"
          class="flex min-h-[80px] flex-1 flex-col gap-2 overflow-y-auto pr-0.5"
          @end="onDragEnd"
        >
          <div
            v-for="task in columnLists[col.key]"
            :key="task.id"
            class="cursor-grab rounded-lg border border-slate-200 bg-white p-3 shadow-xs transition-shadow hover:shadow-sm active:cursor-grabbing dark:border-slate-700 dark:bg-slate-800"
            @click="openEdit(task)"
          >
            <div class="text-xs font-medium text-slate-800 dark:text-slate-100">
              {{ task.title }}
            </div>
            <p
              v-if="task.description"
              class="mt-1 line-clamp-2 text-[11px] text-slate-400"
            >
              {{ task.description }}
            </p>
            <button
              v-if="task.linked_module && task.linked_rel_path"
              type="button"
              :class="[
                'mt-2 flex max-w-full items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] transition-colors',
                isLinkBroken(task)
                  ? 'border-amber-200 bg-amber-50 text-amber-700 hover:bg-amber-100 dark:border-amber-800/80 dark:bg-amber-950/50 dark:text-amber-300 dark:hover:bg-amber-900/60'
                  : 'border-slate-200 bg-slate-50 text-slate-600 hover:border-blue-300 hover:bg-blue-50 hover:text-blue-700 dark:border-slate-700 dark:bg-slate-900/70 dark:text-slate-300 dark:hover:border-blue-700 dark:hover:bg-blue-950/60 dark:hover:text-blue-300',
              ]"
              :title="
                isLinkBroken(task)
                  ? `关联路径已失效：${MODULE_META[task.linked_module]?.label ?? task.linked_module}/${task.linked_rel_path}`
                  : `点击跳转到：${MODULE_META[task.linked_module]?.label ?? task.linked_module}/${task.linked_rel_path}`
              "
              @click.stop="handleJumpTaskLink(task)"
            >
              <AlertCircle v-if="isLinkBroken(task)" class="h-3 w-3 shrink-0" />
              <Folder v-else-if="isLinkDir(task)" class="h-3 w-3 shrink-0 text-amber-500" />
              <File v-else class="h-3 w-3 shrink-0 text-blue-500" />
              <span class="truncate">{{ linkBasename(task.linked_rel_path) }}</span>
              <span v-if="isLinkBroken(task)" class="shrink-0 opacity-80">失效</span>
            </button>
            <div class="mt-2 flex items-center justify-between gap-1">
              <span
                :class="[
                  'rounded px-1.5 py-0.5 text-[10px] font-medium',
                  priorityClass[task.priority],
                ]"
              >
                {{ priorityLabel[task.priority] }}优先级
              </span>
              <span
                v-if="task.due_date"
                :class="[
                  'inline-flex items-center gap-0.5 text-[10px]',
                  isOverdue(task) ? 'font-medium text-rose-600' : 'text-slate-400',
                ]"
              >
                <Calendar class="h-3 w-3" />
                {{ task.due_date }}
              </span>
            </div>
          </div>
        </VueDraggable>
      </div>
    </div>

    <!-- Todo list view -->
    <div
      v-else
      class="flex-1 overflow-y-auto rounded-xl border border-slate-200 bg-white dark:border-slate-800 dark:bg-slate-900"
    >
      <div
        v-if="filteredTasks.length === 0"
        class="py-16 text-center text-xs text-slate-400"
      >
        暂无任务，点击右上角「新建任务」开始记录
      </div>
      <div v-else class="divide-y divide-slate-100 dark:divide-slate-800">
        <div
          v-for="task in filteredTasks"
          :key="task.id"
          class="flex items-center justify-between gap-3 px-4 py-2.5 text-xs hover:bg-slate-50 dark:hover:bg-slate-800/60"
        >
          <div class="flex min-w-0 flex-1 items-center gap-2.5">
            <Checkbox
              :model-value="task.status === 'done'"
              @update:model-value="toggleDone(task)"
            />
            <button
              type="button"
              :class="[
                'truncate text-left',
                task.status === 'done'
                  ? 'text-slate-400 line-through'
                  : 'font-medium text-slate-800 dark:text-slate-100',
              ]"
              @click="openEdit(task)"
            >
              {{ task.title }}
            </button>
          </div>
          <div class="flex shrink-0 items-center gap-2">
            <button
              v-if="task.linked_module && task.linked_rel_path"
              type="button"
              :class="[
                'inline-flex max-w-[180px] items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] transition-colors',
                isLinkBroken(task)
                  ? 'border-amber-200 bg-amber-50 text-amber-700 hover:bg-amber-100 dark:border-amber-800/80 dark:bg-amber-950/50 dark:text-amber-300 dark:hover:bg-amber-900/60'
                  : 'border-slate-200 bg-slate-50 text-slate-600 hover:border-blue-300 hover:bg-blue-50 hover:text-blue-700 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:border-blue-700 dark:hover:bg-blue-950/60 dark:hover:text-blue-300',
              ]"
              :title="
                isLinkBroken(task)
                  ? `关联路径已失效：${MODULE_META[task.linked_module]?.label ?? task.linked_module}/${task.linked_rel_path}`
                  : `跳转到：${MODULE_META[task.linked_module]?.label ?? task.linked_module}/${task.linked_rel_path}`
              "
              @click="handleJumpTaskLink(task)"
            >
              <AlertCircle v-if="isLinkBroken(task)" class="h-3 w-3 shrink-0" />
              <Folder v-else-if="isLinkDir(task)" class="h-3 w-3 shrink-0 text-amber-500" />
              <File v-else class="h-3 w-3 shrink-0 text-blue-500" />
              <span class="truncate">{{ linkBasename(task.linked_rel_path) }}</span>
              <span v-if="isLinkBroken(task)" class="shrink-0 opacity-80">失效</span>
            </button>
            <span
              :class="[
                'rounded px-1.5 py-0.5 text-[10px] font-medium',
                priorityClass[task.priority],
              ]"
            >
              {{ priorityLabel[task.priority] }}
            </span>
            <span class="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] text-slate-500 dark:bg-slate-800 dark:text-slate-300">
              {{ columns.find((c) => c.key === task.status)?.label }}
            </span>
            <span
              v-if="task.due_date"
              :class="[
                'text-[11px]',
                isOverdue(task) ? 'font-medium text-rose-600' : 'text-slate-400',
              ]"
            >
              {{ task.due_date }}
            </span>
          </div>
        </div>
      </div>
    </div>

    <!-- Task create/edit modal -->
    <div
      v-if="modalOpen"
      class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4"
      @click.self="modalOpen = false"
    >
      <form
        class="w-full max-w-md space-y-3 rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900"
        @submit.prevent="saveTask"
      >
        <div class="flex items-center justify-between">
          <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
            {{ editingId ? '编辑任务' : '新建任务' }}
          </h3>
          <button type="button" class="text-slate-400 hover:text-slate-600" @click="modalOpen = false">
            <X class="h-4 w-4" />
          </button>
        </div>

        <input
          v-model="form.title"
          type="text"
          autofocus
          placeholder="任务标题"
          class="w-full rounded-md border border-slate-200 px-3 py-2 text-xs focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
        />
        <textarea
          v-model="form.description"
          rows="3"
          placeholder="详细说明（可选）"
          class="w-full rounded-md border border-slate-200 px-3 py-2 text-xs focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800"
        />

        <div class="grid grid-cols-3 gap-2">
          <div>
            <label class="mb-1 block text-[11px] text-slate-500 dark:text-slate-400">状态</label>
            <Select
              :model-value="form.status"
              :options="statusSelectOptions"
              @update:model-value="(v) => (form.status = v as TaskStatus)"
            />
          </div>
          <div>
            <label class="mb-1 block text-[11px] text-slate-500 dark:text-slate-400">优先级</label>
            <Select
              :model-value="form.priority"
              :options="prioritySelectOptions"
              @update:model-value="(v) => (form.priority = v as TaskPriority)"
            />
          </div>
          <div>
            <label class="mb-1 block text-[11px] text-slate-500 dark:text-slate-400">截止日期</label>
            <input
              v-model="form.due_date"
              type="date"
              class="h-[30px] w-full rounded-md border border-slate-200 bg-white px-2 py-1 text-xs text-slate-800 focus:border-blue-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </div>
        </div>

        <!-- Linked file/folder -->
        <div>
          <label class="mb-1 block text-[11px] text-slate-500 dark:text-slate-400">
            关联资料文件 / 文件夹（可选）
          </label>
          <div
            v-if="form.linked_module && form.linked_rel_path"
            class="flex items-center justify-between gap-2 rounded-md border border-slate-200 bg-slate-50 px-2.5 py-1.5 dark:border-slate-700 dark:bg-slate-800/70"
          >
            <div class="flex min-w-0 items-center gap-1.5 text-[11px]">
              <Link2 class="h-3.5 w-3.5 shrink-0 text-blue-500" />
              <span
                class="shrink-0 rounded bg-blue-50 px-1.5 py-0.5 text-[10px] font-medium text-blue-700 dark:bg-blue-950/70 dark:text-blue-300"
              >
                {{ MODULE_META[form.linked_module].label }}
              </span>
              <span
                class="truncate font-mono text-slate-700 dark:text-slate-200"
                :title="form.linked_rel_path"
              >
                {{ form.linked_rel_path }}
              </span>
            </div>
            <div class="flex shrink-0 items-center gap-1">
              <button
                type="button"
                class="rounded p-1 text-slate-500 hover:bg-slate-200/70 hover:text-blue-600 dark:hover:bg-slate-700"
                title="跳转到该位置"
                @click="jumpFromModal"
              >
                <ExternalLink class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded px-1.5 py-0.5 text-[10px] text-slate-500 hover:bg-slate-200/70 dark:hover:bg-slate-700"
                @click="filePickerOpen = true"
              >
                更换
              </button>
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-rose-50 hover:text-rose-600 dark:hover:bg-rose-950/40"
                title="取消关联"
                @click="clearLinkedFile"
              >
                <X class="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
          <button
            v-else
            type="button"
            class="flex w-full items-center justify-center gap-1.5 rounded-md border border-dashed border-slate-300 bg-slate-50/70 px-3 py-2 text-xs text-slate-500 transition-colors hover:border-blue-400 hover:bg-blue-50/50 hover:text-blue-700 dark:border-slate-700 dark:bg-slate-800/40 dark:text-slate-400 dark:hover:border-blue-700 dark:hover:bg-blue-950/50 dark:hover:text-blue-300"
            @click="filePickerOpen = true"
          >
            <Link2 class="h-3.5 w-3.5" />
            选择项目内文件或文件夹
          </button>
        </div>

        <div class="flex items-center justify-between pt-2">
          <button
            v-if="editingId"
            type="button"
            class="inline-flex items-center gap-1 rounded-md px-2 py-1.5 text-xs text-rose-600 hover:bg-rose-50 dark:text-rose-400 dark:hover:bg-rose-950/50"
            @click="removeTask(editingId)"
          >
            <Trash2 class="h-3.5 w-3.5" />
            删除
          </button>
          <span v-else />
          <div class="flex gap-2">
            <button
              type="button"
              class="rounded-md border border-slate-200 px-3 py-1.5 text-xs dark:border-slate-700"
              @click="modalOpen = false"
            >
              取消
            </button>
            <button
              type="submit"
              class="rounded-md bg-blue-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
            >
              保存
            </button>
          </div>
        </div>
      </form>
    </div>

    <ProjectFilePickerModal
      :open="filePickerOpen"
      :initial-module="form.linked_module"
      :initial-rel-path="form.linked_rel_path"
      @close="filePickerOpen = false"
      @select="onPickLinkedFile"
    />
  </div>
</template>
