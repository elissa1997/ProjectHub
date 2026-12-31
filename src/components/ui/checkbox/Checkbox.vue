<script setup lang="ts">
import { Check } from 'lucide-vue-next'
import { CheckboxIndicator, CheckboxRoot } from 'reka-ui'
import { cn } from '@/lib/utils'

const props = withDefaults(
  defineProps<{
    modelValue?: boolean
    disabled?: boolean
    class?: string
    id?: string
  }>(),
  {
    modelValue: false,
    disabled: false,
    class: undefined,
    id: undefined,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
}>()

function handleUpdate(val: boolean | 'indeterminate') {
  emit('update:modelValue', val === true)
}
</script>

<template>
  <CheckboxRoot
    :id="props.id"
    :model-value="props.modelValue"
    :disabled="props.disabled"
    :class="
      cn(
        'peer inline-flex h-4 w-4 shrink-0 cursor-pointer items-center justify-center rounded-[4px] border border-slate-300 bg-white text-white shadow-xs transition-colors outline-none',
        'hover:border-blue-500/80',
        'focus-visible:ring-2 focus-visible:ring-blue-500/40 focus-visible:ring-offset-1 focus-visible:ring-offset-white',
        'data-[state=checked]:border-blue-600 data-[state=checked]:bg-blue-600',
        'disabled:cursor-not-allowed disabled:opacity-50',
        'dark:border-slate-600 dark:bg-slate-800/80 dark:hover:border-blue-400',
        'dark:focus-visible:ring-blue-400/40 dark:focus-visible:ring-offset-slate-900',
        'dark:data-[state=checked]:border-blue-500 dark:data-[state=checked]:bg-blue-500',
        props.class,
      )
    "
    @update:model-value="handleUpdate"
  >
    <CheckboxIndicator class="flex items-center justify-center text-current">
      <Check class="h-3 w-3 stroke-[3]" />
    </CheckboxIndicator>
  </CheckboxRoot>
</template>
