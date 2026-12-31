<script setup lang="ts">
import { Check, ChevronDown } from 'lucide-vue-next'
import {
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectPortal,
  SelectRoot,
  SelectTrigger,
  SelectValue,
  SelectViewport,
} from 'reka-ui'
import { cn } from '@/lib/utils'

export interface SelectOption {
  value: string
  label: string
}

const props = withDefaults(
  defineProps<{
    modelValue?: string
    options: SelectOption[]
    placeholder?: string
    disabled?: boolean
    class?: string
    title?: string
  }>(),
  {
    modelValue: '',
    placeholder: '请选择',
    disabled: false,
    class: undefined,
    title: undefined,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

// Reka UI SelectItem disallows empty string values; map '' to a sentinel internally.
const EMPTY_SENTINEL = '__PROJECTHUB_EMPTY__'

function toInternal(val: string): string {
  return val === '' ? EMPTY_SENTINEL : val
}

function fromInternal(val: string): string {
  return val === EMPTY_SENTINEL ? '' : val
}
</script>

<template>
  <SelectRoot
    :model-value="toInternal(props.modelValue)"
    :disabled="props.disabled"
    @update:model-value="(v) => emit('update:modelValue', fromInternal(String(v)))"
  >
    <SelectTrigger
      :title="props.title"
      :class="
        cn(
          'inline-flex h-[30px] w-full items-center justify-between gap-2 rounded-md border border-slate-200 bg-white px-2.5 py-1 text-xs text-slate-800 transition-colors outline-none',
          'hover:border-slate-300 focus-visible:border-blue-500 focus-visible:ring-2 focus-visible:ring-blue-500/20',
          'disabled:cursor-not-allowed disabled:opacity-50',
          'dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:hover:border-slate-600 dark:focus-visible:border-blue-500',
          props.class,
        )
      "
    >
      <SelectValue :placeholder="props.placeholder" class="truncate" />
      <ChevronDown class="h-3.5 w-3.5 shrink-0 text-slate-400" />
    </SelectTrigger>

    <SelectPortal>
      <SelectContent
        position="popper"
        :side-offset="4"
        class="z-[100] min-w-[var(--reka-select-trigger-width)] overflow-hidden rounded-lg border border-slate-200 bg-white p-1 text-xs text-slate-800 shadow-lg dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
      >
        <SelectViewport class="max-h-60 overflow-y-auto">
          <SelectItem
            v-for="opt in props.options"
            :key="opt.value"
            :value="toInternal(opt.value)"
            class="relative flex cursor-pointer items-center rounded-md py-1.5 pr-7 pl-2.5 text-xs outline-none select-none data-[highlighted]:bg-blue-50 data-[highlighted]:text-blue-700 data-[state=checked]:font-medium dark:data-[highlighted]:bg-blue-950/70 dark:data-[highlighted]:text-blue-200"
          >
            <SelectItemText>{{ opt.label }}</SelectItemText>
            <SelectItemIndicator
              class="absolute right-2 flex items-center justify-center text-blue-600 dark:text-blue-400"
            >
              <Check class="h-3.5 w-3.5" />
            </SelectItemIndicator>
          </SelectItem>
        </SelectViewport>
      </SelectContent>
    </SelectPortal>
  </SelectRoot>
</template>
