<script setup lang="ts">
import { Plus, X } from 'lucide-vue-next'
import { computed, ref } from 'vue'

const props = withDefaults(
  defineProps<{
    modelValue: string[]
    suggestions?: string[]
    placeholder?: string
  }>(),
  {
    suggestions: () => [
      'Rust',
      'TypeScript',
      'Vue',
      'Python',
      'Java',
      'Go',
      'C#',
      'C++',
      'SQL',
      'GIS',
    ],
    placeholder: '输入标签后按回车添加（如 Rust、Python）',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string[]]
}>()

const inputVal = ref('')

const remainingSuggestions = computed(() =>
  props.suggestions.filter(
    (s) => !props.modelValue.some((t) => t.toLowerCase() === s.toLowerCase()),
  ),
)

function addTag(raw: string) {
  const parts = raw
    .split(/[,，]/)
    .map((s) => s.trim())
    .filter(Boolean)
  if (!parts.length) return
  const next = [...props.modelValue]
  for (const p of parts) {
    if (!next.some((t) => t.toLowerCase() === p.toLowerCase())) {
      next.push(p)
    }
  }
  emit('update:modelValue', next)
  inputVal.value = ''
}

function removeTag(tag: string) {
  emit(
    'update:modelValue',
    props.modelValue.filter((t) => t !== tag),
  )
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Enter' || e.key === ',' || e.key === '，') {
    e.preventDefault()
    addTag(inputVal.value)
  } else if (e.key === 'Backspace' && !inputVal.value && props.modelValue.length > 0) {
    removeTag(props.modelValue[props.modelValue.length - 1])
  }
}
</script>

<template>
  <div class="space-y-2">
    <div
      class="flex min-h-[34px] flex-wrap items-center gap-1.5 rounded-md border border-slate-200 bg-white px-2.5 py-1.5 focus-within:border-blue-500 dark:border-slate-700 dark:bg-slate-800"
    >
      <span
        v-for="tag in modelValue"
        :key="tag"
        class="inline-flex items-center gap-1 rounded-full bg-indigo-50 px-2 py-0.5 text-[11px] font-medium text-indigo-700 dark:bg-indigo-950/70 dark:text-indigo-300"
      >
        {{ tag }}
        <button
          type="button"
          class="rounded-full p-0.5 text-indigo-500 hover:bg-indigo-100 hover:text-indigo-800 dark:text-indigo-300 dark:hover:bg-indigo-900/70"
          @click="removeTag(tag)"
        >
          <X class="h-2.5 w-2.5" />
        </button>
      </span>
      <input
        v-model="inputVal"
        type="text"
        :placeholder="modelValue.length === 0 ? placeholder : '继续添加...'"
        class="min-w-[110px] flex-1 bg-transparent text-xs text-slate-900 placeholder:text-slate-400 focus:outline-none dark:text-slate-100"
        @keydown="handleKeydown"
        @blur="addTag(inputVal)"
      />
    </div>

    <div v-if="remainingSuggestions.length" class="flex flex-wrap items-center gap-1">
      <span class="mr-0.5 text-[10px] text-slate-400">快捷：</span>
      <button
        v-for="s in remainingSuggestions"
        :key="s"
        type="button"
        class="inline-flex items-center gap-0.5 rounded-full border border-slate-200 bg-slate-50 px-2 py-0.5 text-[10px] text-slate-600 transition-colors hover:border-blue-300 hover:bg-blue-50 hover:text-blue-700 dark:border-slate-700 dark:bg-slate-800/80 dark:text-slate-300 dark:hover:border-blue-700 dark:hover:bg-blue-950/60 dark:hover:text-blue-300"
        @click="addTag(s)"
      >
        <Plus class="h-2.5 w-2.5" />
        {{ s }}
      </button>
    </div>
  </div>
</template>
