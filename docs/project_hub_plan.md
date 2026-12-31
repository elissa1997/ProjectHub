# 个人单机项目管理软件设计方案（Tauri 2 + Vue 3 · 细化版）

## 1. 核心定位与设计原则

* **定位**：面向 Windows 个人的纯单机、离线、零账号项目管理桌面软件（交付轻量 `.exe` / 安装包），支持**软件开发项目**与**普通项目**。
* **本版边界调整**：
  * **暂不考虑老项目纳管/迁移**：所有项目统一由软件在 `<工作目录>` 下创建和管理，数据结构大幅简化。
  * **资料模块升级为真实目录的完整文件管理器**，并支持**外部修改实时同步**。
  * **编辑器与外部工具全部收口为全局配置**，不在代码模块里写死具体软件名。
* **四条硬原则**：
  1. **重文件归硬盘，轻状态归数据库**：所有资料与代码直接保存在磁盘真实目录，零导入、零拷贝；任务计划、模块开关、文件备注、全局工具配置等存本地 SQLite。
  2. **双向真实同步**：软件内的操作直接落盘；用户在资源管理器 / Office / GIS 软件里直接改文件，软件界面自动同步刷新。
  3. **GIS 与杂文件友好**：资料模块不限格式、完整保留子文件夹层级（兼容 `.gdb` 目录库、Shapefile 同名文件组），不按后缀自动拆目录。
  4. **不造完整 Git/SVN 轮子**：代码模块聚焦状态查看、提交记录与一键唤起全局配置的 IDE / 外部工具。

---

## 2. 技术栈选型

### 桌面端与后端（Rust + Tauri 2）
| 组件 | 选型 | 说明 |
| :--- | :--- | :--- |
| 桌面框架 | **Tauri 2**（Windows WebView2） | 安装包约 10 MB 级，低内存、秒开 |
| 本地数据库 | **`rusqlite`（`bundled` 特性）** | SQLite 静态编译进 `.exe`，零外部 DLL 依赖 |
| 文件监听同步 | **`notify` + `notify-debouncer-mini`** | 监听当前项目目录的外部增删改重命名，防抖推送前端刷新 |
| 回收站安全删除 | **`trash`** | 删除文件/文件夹优先进 Windows 回收站，防误删 |
| 序列化 | `serde` / `serde_json` | 前后端 IPC 数据交换 |
| SVN XML 解析 | `roxmltree` | 解析 `svn status/log/info --xml`，规避中文编码坑 |
| 常用插件 | `tauri-plugin-dialog` / `tauri-plugin-opener` | 选文件夹/exe、系统默认程序打开 |
| ID 与时间 | `uuid` / `chrono` | ID 生成、时间戳、日期批次目录 |

### 前端（Vue 3）
| 组件 | 选型 | 说明 |
| :--- | :--- | :--- |
| 核心框架 | **Vue 3 + TypeScript + Vite** | 组合式 API，类型安全 |
| 状态管理 | **Pinia** | 项目列表、当前项目/模块、全局工具与设置 |
| 样式与组件 | **Tailwind CSS + `shadcn-vue`** | 现代清爽桌面质感，支持深/浅色 |
| 图标 | **`lucide-vue-next`** | 统一线性图标 |
| 看板拖拽 | **`vue-draggable-plus`** | 顺滑的看板跨列拖拽与同列排序 |

---

## 3. 整体架构与文件同步机制

```mermaid
flowchart LR
    subgraph UI["Vue 3 前端 (WebView2)"]
        S["侧边栏: 项目列表/筛选/新建"]
        M1["代码模块 (Git/SVN + 全局工具启动)"]
        M2["资料模块 x4 (完整文件管理 + 实时同步)"]
        M3["任务计划 (Todo / 看板)"]
        ST["全局设置 (工作目录/编辑器/模板)"]
    end

    subgraph Core["Tauri 2 Rust 后端"]
        DB["SQLite 服务 (rusqlite)"]
        FS["文件操作服务 (CRUD/复制移动/回收站)"]
        WATCH["目录监听服务 (notify 防抖)"]
        VCS["Git/SVN CLI (隐藏黑框)"]
        LAUNCH["全局工具启动器"]
    end

    subgraph Disk["本地磁盘 (工作目录)"]
        META[".projecthub/workspace.db"]
        PRJ["项目目录 (真实子文件夹)"]
        EXT["外部软件 (资源管理器/Office/GIS/IDE)"]
    end

    UI <-->|Tauri IPC| Core
    WATCH -->|fs-changed 事件| M2
    DB <--> META
    FS <--> PRJ
    WATCH -.监听当前活跃项目.-> PRJ
    EXT -.直接修改.-> PRJ
    VCS <--> PRJ
    LAUNCH --> EXT
```

### 外部修改实时同步设计
1. **按需监听范围**：仅监听**当前选中项目**的资料模块目录（切换项目时自动卸载旧监听、挂载新监听），避免监控整个工作目录浪费资源。
2. **防抖合并（250ms）**：Office 保存、GIS 导出 Shapefile（一次写入 4~7 个同名文件）或大文件复制会产生大量事件，经 `notify-debouncer-mini` 合并后只向前端发一次 `fs:changed` 事件。
3. **只刷新受影响视图**：前端收到 `fs:changed` 后，按事件路径判断——仅当变更位于当前正在浏览的子目录（或其直接子项）时静默刷新列表，**尽量保持选中态、滚动位置和展开状态**。
4. **临时文件过滤（仅隐藏不删除）**：列表默认可选项隐藏 `~$*`（Office 临时锁文件）、`Thumbs.db`、`desktop.ini`，防止界面闪烁杂乱；工具栏留一个“显示隐藏/临时文件”开关。
5. **备注（`file_notes`）一致性规则**：
   * 在**软件内**重命名或移动文件/文件夹 → 后端事务同步更新 SQLite 中对应的 `rel_path`（移动文件夹时批量更新其下所有子项前缀）。
   * 在**软件外**（资源管理器）删除或重命名文件 → 不静默丢弃备注，标记为“路径已变化/失效”，在资料模块角落提供轻量“清理失效备注”提示。
6. **大文件复制与冲突保护**：后台异步执行复制/移动，不卡死 UI；若源目录正在被外部程序占用（如 Word 锁定的 `.docx`），返回清晰提示（“文件正被其他程序占用，请关闭后重试”）。

---

## 4. 磁盘目录与便携备份设计

```text
<工作目录>/
├── .projecthub/
│   ├── workspace.db          # 唯一 SQLite 数据库（换电脑拷走整个工作目录即可）
│   └── backups/              # 自动/手动备份的 .db 快照（保留最近 N 份）
├── <项目名 A>/               # 软件开发项目（所有项目均位于工作目录下）
│   ├── 01_代码/
│   ├── 02_参考文件/
│   ├── 03_UI设计/
│   ├── 04_修改与反馈/
│   └── 05_外发资料/
└── <项目名 B>/               # 普通项目（按需关闭“代码”“UI设计”）
    ├── 02_参考文件/
    ├── 04_修改与反馈/
    └── 05_外发资料/
```

* **项目目录名规则**：默认直接使用项目名（自动校验/过滤 Windows 非法字符 `\ / : * ? " < > |` 与重名冲突）；项目在软件内改名时，可选择“仅改显示名”或“同步重命名磁盘目录”。
* **模块开关规则**：
  * **新建项目时开启的模块**：立即在硬盘创建对应子文件夹（`tasks` 除外，仅写库）。
  * **后续补充开启某模块**：立即补建对应子文件夹。
  * **后续关闭某模块**：仅将 `enabled` 设为 `0`、隐藏 Tab，**绝不删除磁盘文件夹**；再次开启时直接复用原目录。

---

## 5. SQLite 数据库设计

### `settings`（全局设置，KV 表）
| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `key` | TEXT PK | `workspace_root`、`theme`、`drop_mode`（`copy`/`move`）、`show_temp_files`、`module_folder_templates`（JSON）、`backup_keep` |
| `value` | TEXT | JSON 或纯文本值 |

### `external_tools`（全局外部工具/编辑器配置）
> [!IMPORTANT]
> 所有 `[VS Code 打开]`、`[IDEA 打开]`、Git/SVN 图形工具、GIS 软件等全部由此表驱动，前端按钮动态渲染，**零硬编码**。

| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `id` | TEXT PK | UUID |
| `name` | TEXT NOT NULL | 显示名，如 `VS Code`、`IntelliJ IDEA`、`PyCharm`、`TortoiseGit`、`QGIS` |
| `exe_path` | TEXT NOT NULL | 可执行文件绝对路径 |
| `args_template` | TEXT NOT NULL | 参数模板，默认 `"{path}"`（占位符：`{path}`、`{parent}`） |
| `kind` | TEXT NOT NULL | `editor`（代码模块主按钮）/ `vcs_gui`（源码工具）/ `general`（资料模块右键“打开方式”） |
| `icon_key` | TEXT | 内置图标标识（`vscode`/`idea`/`git`/`svn`/`terminal`/`app` 等） |
| `show_in_toolbar` | INTEGER | 是否直接作为快捷按钮平铺显示（0/1；0 则收进“更多 ▾”下拉） |
| `is_default` | INTEGER | 是否为同类默认工具（0/1） |
| `enabled` | INTEGER | 是否启用（0/1） |
| `sort_order` | INTEGER | 按钮排序 |

### `projects`（项目主表）
| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `id` | TEXT PK | UUID |
| `name` | TEXT NOT NULL | 项目显示名称 |
| `dir_name` | TEXT NOT NULL UNIQUE | `<工作目录>` 下的真实文件夹名 |
| `project_type` | TEXT NOT NULL | `software`（软件开发）/ `general`（普通项目） |
| `status` | TEXT NOT NULL | `active`（进行中）/ `paused`（暂停）/ `archived`（已归档） |
| `description` | TEXT | 项目简介（可选） |
| `is_pinned` | INTEGER | 是否置顶（0/1） |
| `created_at` | TEXT | ISO 8601 |
| `updated_at` | TEXT | ISO 8601 |

### `project_modules`（项目 6 大模块开关）
| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `project_id` | TEXT | FK → `projects.id`（ON DELETE CASCADE） |
| `module_key` | TEXT | `code` / `reference` / `ui_design` / `feedback` / `delivery` / `tasks` |
| `enabled` | INTEGER | 是否开启（0/1） |
| `folder_name` | TEXT | 真实子目录名（如 `01_代码`；`tasks` 为 NULL） |
| `sort_order` | INTEGER | Tab 显示顺序 |
| **PK** | | `(project_id, module_key)` |

### `code_repos`（代码模块下的 Git/SVN 仓库，支持多仓库）
| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `id` | TEXT PK | UUID |
| `project_id` | TEXT | FK → `projects.id`（ON DELETE CASCADE） |
| `name` | TEXT | 显示名（默认取文件夹名） |
| `rel_path` | TEXT | 相对项目目录的路径（如 `01_代码/web`） |
| `vcs_type` | TEXT | `git` / `svn` |
| `preferred_tool_id` | TEXT | 可选 FK → `external_tools.id`（覆盖全局默认，如后端用 IDEA、前端用 VS Code） |

### `file_notes`（资料模块轻量备注与标签，不改真实文件名）
| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `project_id` | TEXT | FK → `projects.id`（ON DELETE CASCADE） |
| `module_key` | TEXT | `reference` / `ui_design` / `feedback` / `delivery` |
| `rel_path` | TEXT | 相对该模块目录的路径（文件或文件夹） |
| `note` | TEXT | 备注文本（如 `CGCS2000 坐标系`、`最终定稿`） |
| `tag` | TEXT | 可选短标签（如 `定稿` / `待确认` / `已外发`） |
| `updated_at` | TEXT | 更新时间 |
| **PK** | | `(project_id, module_key, rel_path)` |

### `tasks`（任务计划，Todo 与看板共用）
| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `id` | TEXT PK | UUID |
| `project_id` | TEXT | FK → `projects.id`（ON DELETE CASCADE） |
| `title` | TEXT NOT NULL | 任务标题 |
| `description` | TEXT | 详细说明（可选） |
| `status` | TEXT NOT NULL | `todo` / `in_progress` / `review` / `done` |
| `priority` | TEXT | `low` / `medium` / `high` |
| `due_date` | TEXT | 截止日期 `YYYY-MM-DD`（可选） |
| `linked_module` | TEXT | 可选关联资料模块 key |
| `linked_rel_path` | TEXT | 可选关联文件/文件夹相对路径（不复制文件） |
| `sort_order` | REAL | 同列拖拽排序值 |
| `created_at` | TEXT | 创建时间 |
| `updated_at` | TEXT | 更新时间 |

---

## 6. 四个资料模块的完整文件操作设计

四个模块（`参考文件`、`UI设计`、`修改与反馈`、`外发资料`）共用一套增强版 `FileModuleView` 组件，完整覆盖日常文件管理器能力：

| 类别 | 操作清单 | 交互细节 |
| :--- | :--- | :--- |
| **浏览与定位** | 目录树 + 面包屑前进/后退/上级、列表/网格视图、排序（名称/大小/修改时间/类型）、当前目录过滤搜索 | 完整保留子文件夹结构（兼容 `.gdb` 目录库与 Shapefile 同名组） |
| **新建** | 新建文件夹、新建空白文本/Markdown 文件、**快捷日期批次目录**（辅助） | `修改与反馈` 与 `外发资料` 顶栏高亮 `[+ 日期批次]`，一键生成 `YYYY-MM-DD_备注/` |
| **完整 CRUD** | 复制、剪切、粘贴、创建副本（Duplicate）、重命名（`F2`）、移至回收站（`Del`） | 支持 `Ctrl/Shift` **多选批量操作**与 `Ctrl+C / X / V` 快捷键 |
| **导入与拖拽** | 从 Windows 资源管理器**拖入**、按钮选择文件/文件夹导入、**软件内拖入子文件夹移动** | 外部拖入通过 Tauri 原生 `onDragDropEvent` 获取真实绝对路径，按全局设置执行**复制/移动**；同名冲突弹窗（覆盖 / 跳过 / 自动重命名） |
| **打开与协作** | 双击调用系统默认程序打开、右键“在资源管理器中定位”、右键“用已配置工具打开”（来自全局 `external_tools`） | 常见图片支持软件内轻量弹窗预览 |
| **辅助信息** | 轻量备注与短标签（`file_notes`）、显示/隐藏临时文件开关、失效备注清理 | 备注独立存 SQLite，绝不改动原文件名 |
| **实时同步** | `notify` 监听磁盘变化自动刷新 | 右上角显示极简同步指示（已同步 / 刷新中），支持手动点一下刷新兜底 |

> [!TIP]
> **关于 Shapefile / 多文件伴生数据的贴心保护（可选 P1 增强）**：在 `参考文件` 等模块中，删除或重命名 `.shp` 时可以提示是否同步处理同目录下同名的 `.dbf/.shx/.prj/.cpg/.sbn/.sbx`，避免 GIS 数据误拆坏。

---

## 7. 界面与交互布局

### 全局三段式布局
```text
┌───────────────────┬──────────────────────────────────────────────────────────┐
│  ProjectHub       │  当前项目名 [软件开发] [进行中]      [项目设置] [打开目录] │
│  [搜索项目...]    ├──────────────────────────────────────────────────────────┤
│  [全部|进行中|归档]│  [代码] [参考文件] [UI设计] [修改与反馈] [外发资料] [任务] │
│                   ├──────────────────────────────────────────────────────────┤
│  ● 项目 A   [代码] │                                                          │
│    GIS 平台开发    │               当前激活模块的主工作区                      │
│  ○ 项目 B         │                                                          │
│    咨询报告        │                                                          │
│                   │                                                          │
│ ───────────────── │                                                          │
│   [+ 新建项目]    │                                                          │
│   [⚙ 全局设置]    │                                                          │
└───────────────────┴──────────────────────────────────────────────────────────┘
```

### 各模块核心界面
1. **新建项目弹窗**：选预设（软件开发 / 普通项目）→ 输入项目名（自动预览完整创建路径）→ 勾选 6 个模块（实时预览将创建的真实子文件夹清单）→ 可选勾“在代码目录初始化 Git”→ 确认即落盘并打开。
2. **代码模块**：
   * 顶部：`[重新扫描仓库]` `[刷新状态]` + 全局编辑器快捷入口（自动读取 `external_tools` 中 `show_in_toolbar = 1` 的启用项）。
   * 仓库卡片：显示仓库名、`Git/SVN` 徽标、当前分支/URL、改动文件数，右侧动态渲染全局配置的编辑器按钮（若该仓库设置了 `preferred_tool_id` 则置顶高亮，其余收进 `[更多 ▾]`），另附 `[资源管理器]`、`[Tortoise ▾]`（如已配置）。
   * 详情区：**变更文件列表**（M/A/D/? 状态）+ **最近 30~50 条提交记录**。
3. **资料模块（4 合 1）**：见第 6 节；顶栏固定放置 `[新建]` `[导入]` `[复制/剪切/粘贴]` `[排序/视图]` `[刷新]` `[打开系统目录]`，右键菜单与快捷键保持 Windows 肌肉记忆。
4. **任务计划模块**：`[Todo 列表 | 看板]` 双视图切换 + 筛选（全部/未完成/高优/逾期）；四列看板（`待办` / `进行中` / `待确认` / `已完成`）支持 `vue-draggable-plus` 顺滑拖拽；每张任务可挂载一个项目内相对路径（点击直接打开，失效温和提示）。
5. **全局设置页（核心）**：
   * **常规**：工作目录路径、主题（浅色/深色/跟随系统）、文件拖入默认方式（复制/移动）、是否隐藏临时文件（`~$*`）。
   * **模块目录模板**：自定义 5 个文件夹模块的默认子文件夹名（如 `01_代码` ~ `05_外发资料`）。
   * **外部工具与编辑器（全局配置）**：增删改查列表，支持 `[一键自动探测]`（扫本机 `VS Code`、`IntelliJ IDEA`、`PyCharm`、`WebStorm`、`TortoiseGit`、`TortoiseSVN`、`git`、`svn` 等）、手动选择 `.exe`、配置 `args_template`、勾选“直接显示在工具栏”、设为默认、路径有效性绿/红点提示、调整按钮顺序、`[测试启动]`。
   * **数据备份**：一键备份 `.db`、导出 JSON、打开备份目录、自动备份保留份数。

---

## 8. Tauri 2 后端 IPC 接口清单

| 分组 | Command | 功能说明 |
| :--- | :--- | :--- |
| **工作区与设置** | `init_workspace(root)` | 初始化工作目录、`.projecthub/workspace.db` 与建表 |
| | `get_settings()` / `update_settings(patch)` | 读写全局配置 |
| | `backup_workspace()` / `export_json()` | 数据库快照备份与 JSON 导出 |
| **全局工具配置** | `list_tools()` / `save_tool(tool)` / `delete_tool(id)` | 外部工具/编辑器 CRUD 与排序 |
| | `detect_local_tools()` | 自动探测本机已安装编辑器、Tortoise、`git`/`svn` |
| | `validate_tool_path(exe_path)` | 检测工具路径是否有效 |
| | `launch_tool(tool_id, target_path)` | 按 `args_template` 启动全局工具（隐藏无关黑框） |
| **项目与模块** | `list_projects(filter)` | 列表查询、搜索、状态筛选 |
| | `create_project(payload)` | 建目录树 + 写库 + 可选 `git init` |
| | `update_project(id, patch)` | 改显示名/同步改目录名/简介/状态/置顶 |
| | `update_project_modules(id, modules)` | 开关模块（关不删文件，开则补建目录） |
| | `delete_project(id, delete_files)` | 移除登记（默认不删文件，强确认才移至回收站） |
| **文件管理与同步** | `watch_project(project_id)` | 切换 `notify` 监听目标到当前项目 |
| | `list_dir(project_id, module_key, sub_path, include_temp)` | 读取真实目录内容 + 附加 `file_notes` |
| | `create_folder(target, name)` / `create_empty_file(target, name)` | 新建目录/日期批次/空白文件 |
| | `copy_items(sources, dest_dir, conflict_mode)` | 批量复制文件/目录（支持冲突策略） |
| | `move_items(sources, dest_dir, conflict_mode)` | 批量移动/剪切粘贴（同步更新 `file_notes` 路径） |
| | `duplicate_item(path)` | 在同目录创建副本（`文件名 - 副本.ext`） |
| | `rename_item(path, new_name)` | 重命名（同步更新 `file_notes` 路径） |
| | `trash_items(paths)` | 批量移至 Windows 回收站 |
| | `open_default(path)` / `reveal_in_explorer(path)` | 系统默认程序打开 / 资源管理器选中定位 |
| | `save_file_note(...)` / `cleanup_orphan_notes(project_id)` | 读写备注与清理失效备注 |
| **代码与 VCS** | `scan_repos(project_id)` | 扫描代码目录下 1~2 层的 `.git` / `.svn` |
| | `get_repo_status(repo_id)` | `git status` / `svn status --xml` |
| | `get_repo_log(repo_id, limit)` | `git log` / `svn log --xml` |
| | `set_repo_preferred_tool(repo_id, tool_id)` | 为单个仓库指定默认覆盖编辑器（可选） |
| **任务计划** | `list_tasks(project_id)` | 获取项目全部任务 |
| | `create_task` / `update_task` / `delete_task` | 任务增删改与关联文件路径 |
| | `reorder_tasks(updates)` | 看板拖拽批量更新状态与 `sort_order` |

---

## 9. Windows 关键避坑点

1. **隐藏控制台黑框**：Rust 调 `git.exe` / `svn.exe` 时设置 `creation_flags(0x08000000)`（`CREATE_NO_WINDOW`）。
2. **中文路径与编码**：Git 统一加 `-c core.quotepath=false` 按 UTF-8 读取；SVN 统一加 `--xml`。
3. **防止后台等密码卡死**：Git 设 `GIT_TERMINAL_PROMPT=0`；SVN 加 `--non-interactive`。
4. **SVN 命令行工具检测**：若本机缺 `svn.exe`（TortoiseSVN 默认未勾选），界面给出友好引导。
5. **路径安全边界**：所有文件操作在 Rust 层校验目标路径位于当前项目模块目录内，防止误越界删除/覆盖。
6. **GIS/Office 写入抖动与文件锁**：通过 `notify-debouncer-mini`（250ms）防抖 + 隐藏 `~$*` 临时文件 + 捕获文件占用错误提示。

---

## 10. 分期实施路线

### P0（第一版可用）
1. 全局框架、工作目录初始化、SQLite 建库与自动备份。
2. **全局设置**：外部工具/编辑器管理（自动探测 + 手动配置 + 工具栏显示开关）+ 模块目录模板 + 拖入模式。
3. **新建项目**（预设、6 模块开关、自动建子目录）+ 后续模块增减（关不删文件）。
4. **资料模块通用视图**：完整 CRUD（新建目录/复制/剪切/粘贴/重命名/回收站/多选）、外部拖入、软件内移动、面包屑/搜索/列表与网格视图、系统打开/资源管理器定位、**`notify` 实时同步**。
5. **代码模块**：多仓库自动扫描、Git/SVN 状态与最近 30 条日志、动态渲染全局编辑器快捷按钮 + 仓库默认编辑器覆盖。
6. **任务计划**：Todo 列表 + 四列看板拖拽。

### P1（体验打磨）
1. 修改与反馈 / 外发资料：**一键新建日期批次目录**（`YYYY-MM-DD_备注`）。
2. **文件轻量备注与标签** + 失效备注清理 + 图片轻量预览弹窗。
3. **任务关联项目内文件/文件夹**并一键跳转。
4. Shapefile 同名伴生文件联动重命名/删除提示。
5. 跨资料模块拖拽、项目归档筛选、全局搜索、简易 Git/SVN 提交/更新。

---

## 11. 待你确认的细节

1. 资料模块里，**Office 临时锁文件（如 `~$文档.docx`）** 默认隐藏（右上角留开关显示），可以吗？
2. 资料模块中的 **“日期批次快捷按钮”** 和 **“文件轻量备注”** 要不要直接提前放到 P0，还是先放 P1？
3. 本机当前尚未安装 **Rust (`rustup`)** 和 **Visual Studio C++ Build Tools**；方案定稿后需要开始写代码时，你是打算先自己装好环境，还是到时一步步配合？
