<div align="center">

# ProjectHub

**纯单机、离线、零账号的个人项目管理桌面工具**

基于 **Tauri 2 + Vue 3 + Rust + SQLite** 构建

**中文** | [English](README.en.md)

[![Release](https://img.shields.io/github/v/release/elissa1997/ProjectHub?style=flat-square)](https://github.com/elissa1997/ProjectHub/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4?style=flat-square)](https://github.com/elissa1997/ProjectHub/releases/latest)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square)](https://tauri.app/)
[![Vue 3](https://img.shields.io/badge/Vue-3.5-42B883?style=flat-square)](https://vuejs.org/)

</div>

ProjectHub 将个人项目的**代码仓库（Git / SVN）**、**分类资料文件**、**备注与标签**以及**任务看板**整合到一个轻量级本地桌面应用中。所有数据都保存在你自选的本地工作目录（`.projecthub/workspace.db`）中，换电脑直接拷走即可，无需联网或注册账号。

---

## 界面预览

### 代码仓库（浅色 / 深色）

支持多仓库自动扫描或将 `01_code` 直接作为单仓库管理；集成 Git / SVN 状态查看、变更列表、提交记录、远端绑定与推送，以及外部编辑器一键打开（带管理员启动标记）。

![代码仓库视图（浅色）](docs/screenshots/code-light.png)

<details>
<summary>查看深色主题截图</summary>

![代码仓库视图（深色）](docs/screenshots/code-dark.png)

</details>

### 资料模块

支持本地文件实时监听同步、拖入导入、备注与状态标签、图片预览，以及 Shapefile 伴生文件（`.dbf` / `.shx` / `.prj` 等）联动处理。

![资料模块视图](docs/screenshots/files-light.png)

### 任务计划（看板 / Todo 列表）

支持 Todo 列表与四列拖拽看板切换，可为任务绑定项目内的本地文件或文件夹并一键跳转定位，自动检测失效链接。

![任务看板视图](docs/screenshots/tasks-light.png)

### 全局设置与外部工具

统一管理工作目录与备份、主题（浅色 / 深色 / 跟随系统）、默认子目录模板，以及编辑器 / VCS 客户端 / 通用工具（支持一键探测、路径校验和 Windows 管理员身份启动）。

![全局设置视图（深色）](docs/screenshots/settings-dark.png)

---

## 核心特性

- **离线单机，数据归你**：使用本地 SQLite（`.projecthub/workspace.db`）保存元信息，支持工作区手动备份与 JSON 导出，无账号、无云依赖。
- **统一项目目录**：可按模块开关并自定义子目录模板（默认 `01_code`、`02_reference`、`03_ui_design`、`04_feedback`、`05_delivery`），支持项目状态筛选（进行中 / 暂停 / 归档）、标签与置顶。
- **Git / SVN 多仓库管理**：
  - 自动扫描 `01_code` 下多个仓库，也支持在 `自动 / 单仓库 / 多仓库` 模式间切换。
  - 查看变更文件与最近提交，直接执行拉取 / 更新、提交、Git 远端地址绑定与推送。
  - 支持对普通目录一键执行 `git init`（可选 `.gitignore`）或 SVN 导入 / 检出（含常用忽略预设）。
- **资料管理与文件协作**：
  - 实时监听系统目录变动（`notify`），支持拖入复制/移动及冲突处理、列表/网格切换、排序筛选与图片预览。
  - 为文件或文件夹添加备注与预设标签（`定稿` / `待确认` / `已外发` / `重要` / `参考` / `归档`），支持清理孤儿备注。
  - `修改与反馈`、`外发资料` 模块支持按日期批量建夹；Shapefile 重命名/删除时自动提示伴生文件。
- **任务与文件联动**：四列拖拽看板与 Todo 列表双视图，支持优先级、截止日期筛选及关联文件一键跳转。
- **全局搜索（`Ctrl+K`）**：跨项目检索项目名称、任务、备注标签与本地文件。
- **灵活的外部工具集成**：支持为仓库单独指定首选编辑器，并在 Windows 上为特定工具开启**以管理员身份运行**（主程序保持普通权限，不影响文件拖入）。

---

## 下载与使用

前往 [Releases 页面](https://github.com/elissa1997/ProjectHub/releases/latest) 下载最新的 Windows 安装包：

- `ProjectHub_<version>_x64-setup.exe`（NSIS 安装器，推荐）
- `ProjectHub_<version>_x64_en-US.msi`（MSI 安装包）

首次打开后，在**全局设置**中选择一个本地目录作为工作区即可开始使用。

---

## 本地开发

### 环境要求

- [Node.js](https://nodejs.org/)（建议 20+）
- [Rust](https://www.rust-lang.org/)（建议最新 stable）
- Windows 下的 WebView2（Windows 10/11 通常已内置）及 MSVC 构建工具

### 常用命令

```bash
# 安装前端依赖
npm install

# 启动桌面应用开发模式
npm run tauri dev

# TypeScript 类型检查
npm run typecheck

# 构建生产安装包（输出位于 src-tauri/target/release/bundle/）
npm run tauri build
```

---

## 技术栈

- **桌面壳与后端**：Tauri 2、Rust、`rusqlite`（SQLite bundled）、`notify`、`trash`
- **前端**：Vue 3、TypeScript、Pinia、Tailwind CSS v4、reka-ui、lucide-vue-next、vue-draggable-plus、Vite
