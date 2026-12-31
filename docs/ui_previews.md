# ProjectHub UI 预览图集

基于细化版设计方案 [project_hub_plan.md](file:///C:/Users/lxyLB/.gemini/antigravity/brain/6355106a-c41e-4cf0-819f-0181725168b3/project_hub_plan.md) 生成（浅色极简桌面风格 · Tauri 2 + Vue 3）。

````carousel
![代码模块预览：多仓库卡片、Git/SVN 状态、变更文件与提交记录、全局配置的 VS Code/IDEA 快捷打开按钮](C:/Users/lxyLB/.gemini/antigravity/brain/6355106a-c41e-4cf0-819f-0181725168b3/ui_preview_code_1798647275731.jpg)
<!-- slide -->
![任务计划模块预览：Todo 列表/看板双视图切换、四列看板拖拽卡片、优先级/截止日期/关联本地文件标签](C:/Users/lxyLB/.gemini/antigravity/brain/6355106a-c41e-4cf0-819f-0181725168b3/ui_preview_kanban_1798647263534.jpg)
<!-- slide -->
![全局设置页预览：外部工具与编辑器全局配置表、路径有效性状态点、工具栏显示开关、模块默认子文件夹模板](C:/Users/lxyLB/.gemini/antigravity/brain/6355106a-c41e-4cf0-819f-0181725168b3/ui_preview_settings_1798647267240.jpg)
````

> [!NOTE]
> * **第 4 张（资料模块 - 参考文件/外发资料）** 因生图接口临时触发配额上限（约 5 小时后重置），暂未生成。
> * `全局设置` 图中有个别小字存在轻微笔划瑕疵（如“隐藏”“反馈”），仅供参考布局与视觉风格；如需可交互且无错字的完整 4 页面预览，可改用可点击 HTML 原型呈现。

## 预览说明
1. **代码模块**：上方多仓库卡片，右侧按钮直接来自全局配置（如 `VS Code 打开` / `IDEA 打开`），展开可看变更文件与最近提交记录。
2. **任务计划**：顶部一键切换 `Todo 列表` / `看板视图`，卡片支持挂载项目内相对文件路径（如 `03_UI设计/首页_v2.png`、`01_代码/gis-backend`）。
3. **全局设置**：统一管理工作目录、拖入模式、隐藏临时文件、外部工具（自动探测/路径有效检测/工具栏显示开关）及 5 个默认子文件夹模板。
