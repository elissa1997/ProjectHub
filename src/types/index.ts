export type ModuleKey =
  | 'code'
  | 'reference'
  | 'ui_design'
  | 'feedback'
  | 'delivery'
  | 'tasks'

export type FileModuleKey = Exclude<ModuleKey, 'code' | 'tasks'>

export type ProjectType = 'software' | 'general'
export type ProjectStatus = 'active' | 'paused' | 'archived'
export type CodeScanMode = 'auto' | 'root' | 'multi'
export type ToolKind = 'editor' | 'vcs_gui' | 'general'
export type TaskStatus = 'todo' | 'in_progress' | 'review' | 'done'
export type TaskPriority = 'low' | 'medium' | 'high'
export type ConflictMode = 'rename' | 'overwrite' | 'skip'

export interface WorkspaceInfo {
  root: string
  db_path: string
  project_count: number
}

export interface ExternalTool {
  id: string
  name: string
  exe_path: string
  args_template: string
  kind: ToolKind
  icon_key: string | null
  show_in_toolbar: boolean
  is_default: boolean
  enabled: boolean
  run_as_admin: boolean
  sort_order: number
}

export interface ProjectModule {
  project_id: string
  module_key: ModuleKey
  enabled: boolean
  folder_name: string | null
  sort_order: number
}

export interface Project {
  id: string
  name: string
  dir_name: string
  project_type: ProjectType
  status: ProjectStatus
  description: string | null
  tags: string[]
  code_scan_mode?: CodeScanMode
  is_pinned: boolean
  created_at: string
  updated_at: string
  modules: ProjectModule[]
}

export interface ProjectFilter {
  search?: string
  status?: ProjectStatus | 'all'
}

export interface CreateProjectPayload {
  name: string
  dir_name: string
  project_type: ProjectType
  description?: string | null
  tags?: string[]
  enabled_modules: ModuleKey[]
  init_git: boolean
}

export const ENGLISH_DIR_REGEX = /^[A-Za-z0-9][A-Za-z0-9._-]*[A-Za-z0-9]$|^[A-Za-z0-9]$/

export interface CodeRepo {
  id: string
  project_id: string
  name: string
  rel_path: string
  vcs_type: 'git' | 'svn' | 'none'
  has_git?: boolean
  has_svn?: boolean
  preferred_tool_id: string | null
}

export interface PlainFolderCheck {
  has_gitignore: boolean
  heavy_dirs: string[]
  gitignore_entries: string[]
  has_git_cli: boolean
  has_svn_cli: boolean
}

export interface VcsFileChange {
  status: string
  path: string
}

export interface RepoStatus {
  vcs_type: string
  branch_or_url: string
  changes: VcsFileChange[]
  clean: boolean
  has_remote: boolean
  remote_name: string | null
  remote_url: string | null
}

export interface VcsCommit {
  hash: string
  short_hash: string
  author: string
  date: string
  message: string
}

export interface FileNoteItem {
  project_id: string
  module_key: ModuleKey
  rel_path: string
  note: string
  tag: string | null
  updated_at: string
}

export interface GlobalSearchResult {
  kind: 'project' | 'task' | 'note' | 'file'
  project_id: string
  project_name: string
  module_key: ModuleKey | null
  rel_path: string | null
  title: string
  subtitle: string | null
  tag: string | null
  is_dir: boolean
}

export interface ModuleEntryCheck {
  exists: boolean
  is_dir: boolean
  abs_path: string
}

export interface FileEntry {
  name: string
  path: string
  rel_path: string
  is_dir: boolean
  size: number
  modified_at: string | null
  extension: string | null
  note: string | null
  tag: string | null
}

export interface TaskItem {
  id: string
  project_id: string
  title: string
  description: string | null
  status: TaskStatus
  priority: TaskPriority
  due_date: string | null
  linked_module: ModuleKey | null
  linked_rel_path: string | null
  sort_order: number
  created_at: string
  updated_at: string
}

export type SettingsMap = Record<string, string>

export interface FsChangedPayload {
  project_id: string
  paths: string[]
}

export const MODULE_META: Record<
  ModuleKey,
  { label: string; defaultFolder: string | null; isFileModule: boolean }
> = {
  code: { label: '代码', defaultFolder: '01_code', isFileModule: false },
  reference: { label: '参考文件', defaultFolder: '02_reference', isFileModule: true },
  ui_design: { label: 'UI设计', defaultFolder: '03_ui_design', isFileModule: true },
  feedback: { label: '修改与反馈', defaultFolder: '04_feedback', isFileModule: true },
  delivery: { label: '外发资料', defaultFolder: '05_delivery', isFileModule: true },
  tasks: { label: '任务', defaultFolder: null, isFileModule: false },
}

export const MODULE_ORDER: ModuleKey[] = [
  'code',
  'reference',
  'ui_design',
  'feedback',
  'delivery',
  'tasks',
]

export const FOLDER_MODULE_KEYS: Array<Exclude<ModuleKey, 'tasks'>> = [
  'code',
  'reference',
  'ui_design',
  'feedback',
  'delivery',
]

export const FILE_NOTE_TAG_PRESETS = [
  '定稿',
  '待确认',
  '已外发',
  '重要',
  '参考',
  '归档',
]

export function getFileTagClass(tag: string): string {
  switch (tag) {
    case '定稿':
      return 'bg-emerald-50 text-emerald-700 border-emerald-200/80 dark:bg-emerald-950/60 dark:text-emerald-300 dark:border-emerald-800/70'
    case '待确认':
      return 'bg-amber-50 text-amber-700 border-amber-200/80 dark:bg-amber-950/60 dark:text-amber-300 dark:border-amber-800/70'
    case '已外发':
      return 'bg-blue-50 text-blue-700 border-blue-200/80 dark:bg-blue-950/60 dark:text-blue-300 dark:border-blue-800/70'
    case '重要':
      return 'bg-rose-50 text-rose-700 border-rose-200/80 dark:bg-rose-950/60 dark:text-rose-300 dark:border-rose-800/70'
    case '归档':
      return 'bg-slate-100 text-slate-600 border-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:border-slate-700'
    default:
      return 'bg-indigo-50 text-indigo-700 border-indigo-200/80 dark:bg-indigo-950/60 dark:text-indigo-300 dark:border-indigo-800/70'
  }
}

export const IMAGE_EXTENSIONS = new Set([
  'png',
  'jpg',
  'jpeg',
  'gif',
  'webp',
  'bmp',
  'svg',
  'ico',
  'avif',
])

export function isImageExtension(ext?: string | null): boolean {
  return !!ext && IMAGE_EXTENSIONS.has(ext.toLowerCase())
}

export function getImageMimeType(ext?: string | null): string {
  switch ((ext ?? '').toLowerCase()) {
    case 'jpg':
    case 'jpeg':
      return 'image/jpeg'
    case 'png':
      return 'image/png'
    case 'gif':
      return 'image/gif'
    case 'webp':
      return 'image/webp'
    case 'bmp':
      return 'image/bmp'
    case 'svg':
      return 'image/svg+xml'
    case 'ico':
      return 'image/x-icon'
    case 'avif':
      return 'image/avif'
    default:
      return 'application/octet-stream'
  }
}

export function formatFileSize(bytes: number): string {
  if (bytes <= 0) return '-'
  const units = ['B', 'KB', 'MB', 'GB']
  let i = 0
  let v = bytes
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024
    i++
  }
  return `${v < 10 && i > 0 ? v.toFixed(1) : Math.round(v)} ${units[i]}`
}
