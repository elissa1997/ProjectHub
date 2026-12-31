<script setup lang="ts">
import {
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  FolderOpen,
  RotateCcw,
  StickyNote,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-vue-next'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { api } from '@/lib/tauri'
import {
  formatFileSize,
  getFileTagClass,
  getImageMimeType,
  type FileEntry,
} from '@/types'

const props = defineProps<{
  open: boolean
  entry: FileEntry | null
  images: FileEntry[]
  suspendShortcuts?: boolean
}>()

const emit = defineEmits<{
  close: []
  select: [entry: FileEntry]
  editNote: [entry: FileEntry]
}>()

const objectUrl = ref<string | null>(null)
const loading = ref(false)
const errorMsg = ref('')
const zoom = ref(1)
const naturalSize = ref<{ w: number; h: number } | null>(null)

const currentIndex = computed(() =>
  props.entry ? props.images.findIndex((img) => img.path === props.entry!.path) : -1,
)
const hasPrev = computed(() => currentIndex.value > 0)
const hasNext = computed(
  () => currentIndex.value >= 0 && currentIndex.value < props.images.length - 1,
)

function revokeUrl() {
  if (objectUrl.value) {
    URL.revokeObjectURL(objectUrl.value)
    objectUrl.value = null
  }
}

async function loadImage(entry: FileEntry) {
  loading.value = true
  errorMsg.value = ''
  naturalSize.value = null
  zoom.value = 1
  revokeUrl()
  try {
    const buf = await api.readImagePreview(entry.path)
    // Ignore stale response if user switched image
    if (props.entry?.path !== entry.path) return
    const mime = getImageMimeType(entry.extension)
    const blob = new Blob([buf], { type: mime })
    objectUrl.value = URL.createObjectURL(blob)
  } catch (err) {
    if (props.entry?.path !== entry.path) return
    errorMsg.value = String(err)
  } finally {
    if (props.entry?.path === entry.path) {
      loading.value = false
    }
  }
}

function onImgLoad(e: Event) {
  const img = e.target as HTMLImageElement | null
  if (img && img.naturalWidth > 0) {
    naturalSize.value = { w: img.naturalWidth, h: img.naturalHeight }
  }
}

function prevImage() {
  if (!hasPrev.value) return
  emit('select', props.images[currentIndex.value - 1])
}

function nextImage() {
  if (!hasNext.value) return
  emit('select', props.images[currentIndex.value + 1])
}

function zoomIn() {
  zoom.value = Math.min(4, Math.round((zoom.value + 0.25) * 100) / 100)
}

function zoomOut() {
  zoom.value = Math.max(0.25, Math.round((zoom.value - 0.25) * 100) / 100)
}

function resetZoom() {
  zoom.value = 1
}

function handleWheel(e: WheelEvent) {
  if (!props.open) return
  e.preventDefault()
  if (e.deltaY < 0) zoomIn()
  else zoomOut()
}

function handleKeydown(e: KeyboardEvent) {
  if (!props.open || props.suspendShortcuts) return
  const tag = (e.target as HTMLElement | null)?.tagName
  if (tag === 'INPUT' || tag === 'TEXTAREA') return
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
  } else if (e.key === 'ArrowLeft') {
    e.preventDefault()
    prevImage()
  } else if (e.key === 'ArrowRight') {
    e.preventDefault()
    nextImage()
  } else if (e.key === '+' || e.key === '=') {
    zoomIn()
  } else if (e.key === '-') {
    zoomOut()
  } else if (e.key === '0') {
    resetZoom()
  }
}

watch(
  () => [props.open, props.entry?.path],
  ([isOpen]) => {
    if (isOpen && props.entry) {
      void loadImage(props.entry)
    } else {
      revokeUrl()
      naturalSize.value = null
      errorMsg.value = ''
    }
  },
  { immediate: true },
)

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleKeydown)
  revokeUrl()
})
</script>

<template>
  <div
    v-if="open && entry"
    class="fixed inset-0 z-50 flex flex-col bg-slate-950/88 text-white backdrop-blur-xs"
    @click.self="emit('close')"
  >
    <!-- Top bar -->
    <div class="flex h-12 shrink-0 items-center justify-between gap-4 border-b border-white/10 px-4">
      <div class="flex min-w-0 items-center gap-2.5">
        <span class="truncate text-sm font-medium">{{ entry.name }}</span>
        <span
          v-if="entry.tag"
          :class="['shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-medium', getFileTagClass(entry.tag)]"
        >
          {{ entry.tag }}
        </span>
        <span v-if="images.length > 1" class="shrink-0 text-[11px] text-slate-400">
          {{ currentIndex + 1 }} / {{ images.length }}
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-1.5">
        <button
          type="button"
          class="rounded-md p-1.5 text-slate-300 hover:bg-white/10 hover:text-white"
          title="缩小 (-)"
          @click="zoomOut"
        >
          <ZoomOut class="h-4 w-4" />
        </button>
        <span class="w-11 text-center text-[11px] text-slate-300">
          {{ Math.round(zoom * 100) }}%
        </span>
        <button
          type="button"
          class="rounded-md p-1.5 text-slate-300 hover:bg-white/10 hover:text-white"
          title="放大 (+)"
          @click="zoomIn"
        >
          <ZoomIn class="h-4 w-4" />
        </button>
        <button
          type="button"
          class="rounded-md p-1.5 text-slate-300 hover:bg-white/10 hover:text-white"
          title="重置缩放 (0)"
          @click="resetZoom"
        >
          <RotateCcw class="h-3.5 w-3.5" />
        </button>

        <div class="mx-1 h-4 w-px bg-white/15" />

        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md px-2.5 py-1.5 text-xs text-slate-200 hover:bg-white/10"
          @click="emit('editNote', entry)"
        >
          <StickyNote class="h-3.5 w-3.5" />
          备注
        </button>
        <button
          type="button"
          class="rounded-md p-1.5 text-slate-300 hover:bg-white/10 hover:text-white"
          title="在资源管理器中定位"
          @click="api.revealInExplorer(entry.path)"
        >
          <FolderOpen class="h-4 w-4" />
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1 rounded-md bg-white/10 px-2.5 py-1.5 text-xs text-white hover:bg-white/20"
          @click="api.openDefault(entry.path)"
        >
          <ExternalLink class="h-3.5 w-3.5" />
          默认程序
        </button>
        <button
          type="button"
          class="ml-1 rounded-md p-1.5 text-slate-300 hover:bg-white/10 hover:text-white"
          title="关闭 (Esc)"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>
    </div>

    <!-- Image canvas -->
    <div
      class="relative flex flex-1 items-center justify-center overflow-auto p-6"
      @click.self="emit('close')"
      @wheel="handleWheel"
    >
      <button
        v-if="hasPrev"
        type="button"
        class="fixed top-1/2 left-4 z-10 -translate-y-1/2 rounded-full bg-black/50 p-2.5 text-white/80 transition hover:bg-black/75 hover:text-white"
        title="上一张 (←)"
        @click.stop="prevImage"
      >
        <ChevronLeft class="h-5 w-5" />
      </button>

      <div v-if="loading" class="text-xs text-slate-300">正在加载图片...</div>
      <div
        v-else-if="errorMsg"
        class="max-w-md rounded-xl border border-white/10 bg-slate-900/90 p-5 text-center"
      >
        <p class="text-xs text-rose-300">{{ errorMsg }}</p>
        <button
          type="button"
          class="mt-3 rounded-md bg-blue-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-blue-700"
          @click="api.openDefault(entry.path)"
        >
          用系统默认程序打开
        </button>
      </div>
      <img
        v-else-if="objectUrl"
        :src="objectUrl"
        :alt="entry.name"
        :style="{ transform: `scale(${zoom})` }"
        class="max-h-full max-w-full rounded object-contain shadow-2xl transition-transform duration-150 select-none"
        draggable="false"
        @load="onImgLoad"
      />

      <button
        v-if="hasNext"
        type="button"
        class="fixed top-1/2 right-4 z-10 -translate-y-1/2 rounded-full bg-black/50 p-2.5 text-white/80 transition hover:bg-black/75 hover:text-white"
        title="下一张 (→)"
        @click.stop="nextImage"
      >
        <ChevronRight class="h-5 w-5" />
      </button>
    </div>

    <!-- Bottom info bar -->
    <div
      class="flex shrink-0 items-center justify-between gap-4 border-t border-white/10 bg-black/25 px-4 py-2 text-[11px] text-slate-300"
    >
      <div class="flex min-w-0 items-center gap-3">
        <span v-if="naturalSize">{{ naturalSize.w }} × {{ naturalSize.h }}</span>
        <span>{{ formatFileSize(entry.size) }}</span>
        <span v-if="entry.modified_at">{{ entry.modified_at }}</span>
      </div>
      <div v-if="entry.note" class="max-w-xl truncate text-slate-200" :title="entry.note">
        备注：{{ entry.note }}
      </div>
    </div>
  </div>
</template>
