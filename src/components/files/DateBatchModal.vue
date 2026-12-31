<script setup lang="ts">
import { CalendarPlus, Folder, X } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import type { FileModuleKey } from '@/types'

const props = defineProps<{
  open: boolean
  moduleKey: FileModuleKey
  existingNames: string[]
}>()

const emit = defineEmits<{
  close: []
  confirm: [payload: { folderName: string; enterAfterCreate: boolean }]
}>()

function formatTodayLocal(): string {
  const now = new Date()
  const y = now.getFullYear()
  const m = String(now.getMonth() + 1).padStart(2, '0')
  const d = String(now.getDate()).padStart(2, '0')
  return `${y}-${m}-${d}`
}

const dateStr = ref(formatTodayLocal())
const remark = ref('')
const enterAfterCreate = ref(true)
const errorMsg = ref('')

const remarkPresets = computed(() =>
  props.moduleKey === 'delivery'
    ? ['初稿交付', '正式版', '汇报材料', '补充资料']
    : ['甲方反馈', '内部评审', '问题修复', '二次确认'],
)

const sanitizedPreview = computed(() => {
  const d = dateStr.value.trim() || formatTodayLocal()
  const r = remark.value.trim()
  return r ? `${d}_${r}` : d
})

const hasInvalidChars = computed(() =>
  /[\\/:*?"<>|]/.test(sanitizedPreview.value),
)

const isDuplicate = computed(() =>
  props.existingNames.some(
    (n) => n.toLowerCase() === sanitizedPreview.value.toLowerCase(),
  ),
)

watch(
  () => props.open,
  (val) => {
    if (val) {
      dateStr.value = formatTodayLocal()
      remark.value = ''
      enterAfterCreate.value = true
      errorMsg.value = ''
    }
  },
)

function applyPreset(p: string) {
  remark.value = p
  errorMsg.value = ''
}

function submit() {
  errorMsg.value = ''
  const name = sanitizedPreview.value.trim()
  if (!name) {
    errorMsg.value = '目录名不能为空'
    return
  }
  if (hasInvalidChars.value) {
    errorMsg.value = '备注不能包含 \\ / : * ? " < > | 等非法字符'
    return
  }
  if (/[. ]$/.test(name)) {
    errorMsg.value = '目录名不能以点或空格结尾'
    return
  }
  if (isDuplicate.value) {
    errorMsg.value = `当前目录已存在「${name}」，请修改备注或日期`
    return
  }
  emit('confirm', {
    folderName: name,
    enterAfterCreate: enterAfterCreate.value,
  })
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/45 p-4 backdrop-blur-[1px]"
    @click.self="emit('close')"
  >
    <form
      class="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-xl dark:border-slate-700 dark:bg-slate-900"
      @submit.prevent="submit"
    >
      <div class="mb-4 flex items-center justify-between">
        <div class="flex items-center gap-2">
          <div
            class="flex h-8 w-8 items-center justify-center rounded-lg bg-emerald-50 text-emerald-600 dark:bg-emerald-950/70 dark:text-emerald-300"
          >
            <CalendarPlus class="h-4 w-4" />
          </div>
          <div>
            <h3 class="text-sm font-semibold text-slate-900 dark:text-slate-100">
              新建日期批次目录
            </h3>
            <p class="text-[11px] text-slate-400">
              快速按「日期_备注」归档本轮{{ moduleKey === 'delivery' ? '外发资料' : '修改与反馈' }}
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

      <div class="space-y-3.5">
        <div>
          <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
            批次日期
          </label>
          <input
            v-model="dateStr"
            type="date"
            class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
          />
        </div>

        <div>
          <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
            批次备注 <span class="font-normal text-slate-400">（可选）</span>
          </label>
          <input
            v-model="remark"
            type="text"
            autofocus
            :placeholder="moduleKey === 'delivery' ? '如：初稿交付、v1.0正式版' : '如：甲方反馈、第一轮评审'"
            class="w-full rounded-md border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-900 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            @input="errorMsg = ''"
          />
          <div class="mt-2 flex flex-wrap items-center gap-1.5">
            <span class="text-[10px] text-slate-400">快捷备注：</span>
            <button
              v-for="p in remarkPresets"
              :key="p"
              type="button"
              :class="[
                'rounded-full border px-2 py-0.5 text-[10px] transition-colors',
                remark === p
                  ? 'border-emerald-300 bg-emerald-50 text-emerald-700 dark:border-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300'
                  : 'border-slate-200 bg-slate-50 text-slate-600 hover:border-emerald-300 hover:bg-emerald-50/70 hover:text-emerald-700 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300',
              ]"
              @click="applyPreset(p)"
            >
              {{ p }}
            </button>
          </div>
        </div>

        <!-- Live preview -->
        <div
          class="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 dark:border-slate-700 dark:bg-slate-800/70"
        >
          <div class="text-[10px] text-slate-400">将创建目录：</div>
          <div class="mt-1 flex items-center gap-1.5 text-xs font-medium text-slate-800 dark:text-slate-100">
            <Folder class="h-4 w-4 shrink-0 text-amber-500" />
            <span class="truncate font-mono">{{ sanitizedPreview }}</span>
          </div>
        </div>

        <label class="flex cursor-pointer items-center gap-2 text-xs text-slate-600 dark:text-slate-300">
          <input
            v-model="enterAfterCreate"
            type="checkbox"
            class="h-3.5 w-3.5 rounded border-slate-300 text-emerald-600 focus:ring-emerald-500"
          />
          创建后立即进入该目录
        </label>

        <p
          v-if="errorMsg || hasInvalidChars || isDuplicate"
          class="text-[11px] text-rose-600 dark:text-rose-400"
        >
          {{
            errorMsg ||
            (hasInvalidChars
              ? '备注不能包含 \\ / : * ? " < > | 等非法字符'
              : `当前目录已存在「${sanitizedPreview}」`)
          }}
        </p>
      </div>

      <div class="mt-5 flex justify-end gap-2">
        <button
          type="button"
          class="rounded-md border border-slate-200 px-3 py-1.5 text-xs text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          取消
        </button>
        <button
          type="submit"
          :disabled="hasInvalidChars || isDuplicate"
          class="rounded-md bg-emerald-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-emerald-700 disabled:opacity-50"
        >
          立即创建
        </button>
      </div>
    </form>
  </div>
</template>
