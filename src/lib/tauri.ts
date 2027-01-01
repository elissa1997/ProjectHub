import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  CodeRepo,
  CodeScanMode,
  ConflictMode,
  CreateProjectPayload,
  ExternalTool,
  FileEntry,
  FileNoteItem,
  FsChangedPayload,
  GlobalSearchResult,
  ModuleEntryCheck,
  ModuleKey,
  PlainFolderCheck,
  Project,
  ProjectFilter,
  ProjectModule,
  RepoStatus,
  SettingsMap,
  TaskItem,
  VcsCommit,
  WorkspaceInfo,
} from '@/types'

export const api = {
  // Workspace & settings
  initWorkspace: (root: string) =>
    invoke<WorkspaceInfo>('init_workspace', { root }),
  getSettings: () => invoke<SettingsMap>('get_settings'),
  updateSettings: (patch: SettingsMap) =>
    invoke<SettingsMap>('update_settings', { patch }),
  backupWorkspace: () => invoke<string>('backup_workspace'),
  exportJson: () => invoke<string>('export_json'),
  openBackupDir: () => invoke<void>('open_backup_dir'),

  // External tools
  listTools: () => invoke<ExternalTool[]>('list_tools'),
  saveTool: (tool: ExternalTool) => invoke<ExternalTool>('save_tool', { tool }),
  deleteTool: (id: string) => invoke<void>('delete_tool', { id }),
  detectLocalTools: () => invoke<ExternalTool[]>('detect_local_tools'),
  validateToolPath: (exePath: string) =>
    invoke<boolean>('validate_tool_path', { exePath }),
  launchTool: (toolId: string, targetPath: string) =>
    invoke<void>('launch_tool', { toolId, targetPath }),

  // Projects & modules
  listProjects: (filter?: ProjectFilter) =>
    invoke<Project[]>('list_projects', { filter: filter ?? null }),
  createProject: (payload: CreateProjectPayload) =>
    invoke<Project>('create_project', { payload }),
  updateProject: (id: string, patch: Partial<Project>) =>
    invoke<Project>('update_project', { id, patch }),
  updateProjectModules: (id: string, modules: ProjectModule[]) =>
    invoke<ProjectModule[]>('update_project_modules', { id, modules }),
  deleteProject: (id: string, deleteFiles: boolean) =>
    invoke<void>('delete_project', { id, deleteFiles }),

  // Files & watcher
  watchProject: (projectId: string) =>
    invoke<void>('watch_project', { projectId }),
  unwatchProject: () => invoke<void>('unwatch_project'),
  getModulePath: (projectId: string, moduleKey: ModuleKey) =>
    invoke<string>('get_module_path', { projectId, moduleKey }),
  openProjectDir: (projectId: string) =>
    invoke<void>('open_project_dir', { projectId }),
  listDir: (
    projectId: string,
    moduleKey: ModuleKey,
    subPath: string,
    includeTemp: boolean,
  ) =>
    invoke<FileEntry[]>('list_dir', {
      projectId,
      moduleKey,
      subPath,
      includeTemp,
    }),
  createFolder: (target: string, name: string) =>
    invoke<string>('create_folder', { target, name }),
  createEmptyFile: (target: string, name: string) =>
    invoke<string>('create_empty_file', { target, name }),
  copyItems: (
    sources: string[],
    destDir: string,
    conflictMode: ConflictMode,
  ) => invoke<void>('copy_items', { sources, destDir, conflictMode }),
  moveItems: (
    sources: string[],
    destDir: string,
    conflictMode: ConflictMode,
  ) => invoke<void>('move_items', { sources, destDir, conflictMode }),
  duplicateItem: (path: string) => invoke<string>('duplicate_item', { path }),
  renameItem: (path: string, newName: string, includeCompanions = false) =>
    invoke<string>('rename_item', { path, newName, includeCompanions }),
  findShapefileCompanions: (path: string) =>
    invoke<string[]>('find_shapefile_companions', { path }),
  trashItems: (paths: string[]) => invoke<void>('trash_items', { paths }),
  openDefault: (path: string) => invoke<void>('open_default', { path }),
  revealInExplorer: (path: string) =>
    invoke<void>('reveal_in_explorer', { path }),
  saveFileNote: (
    projectId: string,
    moduleKey: ModuleKey,
    relPath: string,
    note: string,
    tag: string | null,
  ) =>
    invoke<void>('save_file_note', {
      projectId,
      moduleKey,
      relPath,
      note,
      tag,
    }),
  listOrphanNotes: (projectId: string, moduleKey?: ModuleKey) =>
    invoke<FileNoteItem[]>('list_orphan_notes', {
      projectId,
      moduleKey: moduleKey ?? null,
    }),
  cleanupOrphanNotes: (projectId: string, moduleKey?: ModuleKey) =>
    invoke<number>('cleanup_orphan_notes', {
      projectId,
      moduleKey: moduleKey ?? null,
    }),
  checkModuleEntry: (
    projectId: string,
    moduleKey: ModuleKey,
    relPath: string,
  ) =>
    invoke<ModuleEntryCheck>('check_module_entry', {
      projectId,
      moduleKey,
      relPath,
    }),
  readImagePreview: (path: string) =>
    invoke<ArrayBuffer>('read_image_preview', { path }),
  globalSearch: (query: string, limit?: number) =>
    invoke<GlobalSearchResult[]>('global_search', {
      query,
      limit: limit ?? 50,
    }),

  // Code & VCS
  scanRepos: (projectId: string) =>
    invoke<CodeRepo[]>('scan_repos', { projectId }),
  setCodeScanMode: (projectId: string, mode: CodeScanMode) =>
    invoke<CodeRepo[]>('set_code_scan_mode', { projectId, mode }),
  getRepoStatus: (repoId: string) =>
    invoke<RepoStatus>('get_repo_status', { repoId }),
  getRepoLog: (repoId: string, limit?: number) =>
    invoke<VcsCommit[]>('get_repo_log', { repoId, limit: limit ?? 30 }),
  setRepoPreferredTool: (repoId: string, toolId: string | null) =>
    invoke<void>('set_repo_preferred_tool', { repoId, toolId }),
  setRepoActiveVcs: (repoId: string, vcsType: 'git' | 'svn') =>
    invoke<CodeRepo>('set_repo_active_vcs', { repoId, vcsType }),
  inspectPlainFolder: (repoId: string) =>
    invoke<PlainFolderCheck>('inspect_plain_folder', { repoId }),
  vcsInitGit: (
    repoId: string,
    initialCommit: boolean,
    commitMessage?: string,
    createGitignore = false,
    gitignoreContent?: string,
  ) =>
    invoke<string>('vcs_init_git', {
      repoId,
      initialCommit,
      commitMessage: commitMessage ?? null,
      createGitignore,
      gitignoreContent: gitignoreContent ?? null,
    }),
  vcsImportSvn: (payload: {
    repoId: string
    url: string
    mode: 'import_and_checkout' | 'checkout_only'
    message?: string
    ignores?: string
    writeSvnIgnore?: boolean
    username?: string
    password?: string
  }) =>
    invoke<string>('vcs_import_svn', {
      repoId: payload.repoId,
      url: payload.url,
      mode: payload.mode,
      message: payload.message ?? null,
      ignores: payload.ignores ?? null,
      writeSvnIgnore: payload.writeSvnIgnore ?? false,
      username: payload.username ?? null,
      password: payload.password ?? null,
    }),
  vcsUpdateRepo: (repoId: string) =>
    invoke<string>('vcs_update_repo', { repoId }),
  vcsPushRepo: (repoId: string) =>
    invoke<string>('vcs_push_repo', { repoId }),
  vcsSetRemote: (repoId: string, name: string | null, url: string) =>
    invoke<string>('vcs_set_remote', { repoId, name, url }),
  vcsCommitRepo: (repoId: string, message: string) =>
    invoke<string>('vcs_commit_repo', { repoId, message }),

  // Tasks
  listTasks: (projectId: string) =>
    invoke<TaskItem[]>('list_tasks', { projectId }),
  createTask: (payload: Partial<TaskItem>) =>
    invoke<TaskItem>('create_task', { payload }),
  updateTask: (id: string, patch: Partial<TaskItem>) =>
    invoke<TaskItem>('update_task', { id, patch }),
  deleteTask: (id: string) => invoke<void>('delete_task', { id }),
  reorderTasks: (
    updates: Array<{ id: string; status: string; sort_order: number }>,
  ) => invoke<void>('reorder_tasks', { updates }),

  // Events
  onFsChanged: (
    handler: (payload: FsChangedPayload) => void,
  ): Promise<UnlistenFn> =>
    listen<FsChangedPayload>('fs:changed', (event) => handler(event.payload)),
}
