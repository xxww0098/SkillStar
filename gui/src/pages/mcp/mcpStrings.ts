import { locale } from "../../services/locale";

export interface McpDictionary {
  tabManaged: string;
  tabStore: string;
  tabProject: string;
  tabCalls: string;
  searchManaged: string;
  searchStore: string;
  btnPaste: string;
  btnNew: string;
  btnMore: string;
  btnSync: string;
  btnProbe: string;
  probing: string;
  probingShort: string;
  countSuffix: string;
  pausedLabel: string;
  activeLabel: string;
  unmanagedSubtitle: string;
  adoptAllBtn: string;
  adoptBtn: string;
  dropFoundBtn: string;
  warningsTitle: string;
  warningsRetrySync: string;
  emptyManagedTitle: string;
  emptyManagedBody: string;
  emptyStoreBtn: string;
  emptyAddBtn: string;
  noMatchTitle: string;
  statusFilterAll: string;
  statusFilterActive: string;
  statusFilterPaused: string;
  detailCommand: string;
  detailUrl: string;
  detailConnectionTitle: string;
  detailEnvCount: string;
  detailHeadersCount: string;
  detailToolsEmpty: string;
  detailEdit: string;
  detailSyncSummary: string;
  deleteConfirmTitle: string;
  deleteConfirmBody: string;
  deleteConfirmOk: string;
  storeOnlineToggle: string;
  storeOnlineHint: string;
  storeFeatured: string;
  storeInstalled: string;
  storeInstall: string;
  storeSetupBadge: string;
  storeSignInBadge: string;
  storeEmpty: string;
  storeTryOnlineBtn: string;
  storeInstallModalTitle: string;
  storeNameLabel: string;
  storeAgentsLabel: string;
  modalEditTitle: string;
  modalNewTitle: string;
  addModePaste: string;
  addModeManual: string;
  modalAdvancedToggle: string;
  modalPasteTitle: string;
  modalPasteHintText: string;
  modalPastePlaceholder: string;
  modalPasteParseBtn: string;
  modalPasteDetected: string;
  modalNameLabel: string;
  modalTransportLabel: string;
  modalCommandLabel: string;
  modalArgsLabel: string;
  modalEnvLabel: string;
  modalUrlLabel: string;
  modalHeadersLabel: string;
  modalTimeoutLabel: string;
  modalSaveBtn: string;
  projectTitle: string;
  projectCountBadge: string;
  projectSubtitle: string;
  projectCopyBtn: string;
  projectCopied: string;
  projectGoServersBtn: string;
  syncDoneToast: string;
  adoptedToast: string;
  adoptedAllToast: string;
  savedToast: string;
  removedToast: string;
  removeFoundToast: string;
  removeFoundFailedToast: string;
  storeInstalledToast: string;
  sortAsc: string;
  sortDesc: string;
  selectBtn: string;
  cancelSelectBtn: string;
  unprobedLabel: string;
  probeFailedLabel: string;
  toolsUnit: string;
  libraryTitle: string;
  foundLabel: string;
  foundExpand: string;
  foundCollapse: string;
  foundAgentsPrefix: string;
  foundMoreAgents: string;
  foundEmptyHint: string;
  agentBlockTitle: string;
  agentScopeInstalled: string;
  agentScopeAll: string;
  agentShowAll: string;
  agentShowInstalled: string;
  agentSearch: string;
  agentAllOn: string;
  agentAllOff: string;
  agentEnabledSuffix: string;
  agentNoMatch: string;
  agentAbsentTag: string;
  toolsSectionTitle: string;
  rowAgentsNone: string;
  rowAgentToggleTip: string;
  copyCommand: string;
  copiedToast: string;
  detailPausedNotice: string;
  batchSelectedCount: string;
  batchEnable: string;
  batchPause: string;
  batchDelete: string;
  batchSelectAll: string;
  batchClear: string;
  batchDoneBtn: string;
  storeFilterAll: string;
  storeFilterFeatured: string;
  storeFilterStdio: string;
  storeFilterRemote: string;
  storeOnlineLabel: string;
  libraryProbeAll: string;
  discoveryLosslessHint: string;
  detailAgentConflict: string;
  detailUnprobedHint: string;
  detailCopyCode: string;
  detailCopied: string;
  projectSelectAgent: string;
  projectEmpty: string;
  storeRequiredFieldError: string;
  storeNoAgentsNotice: string;
  storeNoAgentsBlocked: string;
  storeAlreadyInstalledHint: string;
  storeCloneBtn: string;
  storeOpenExistingBtn: string;
  storeInstallRequiredTag: string;
  validationNameRequired: string;
  validationCommandRequired: string;
  validationUrlRequired: string;
  validationUrlInvalid: string;
  validationArgsUnterminatedQuote: string;
  validationEnvFormat: string;
  validationHeaderFormat: string;
  validationTimeoutInvalid: string;
  btnBackups: string;
  backupsModalTitle: string;
  backupsSubtitle: string;
  backupsEmpty: string;
  backupsAbsentBadge: string;
  backupsSnapshotBadge: string;
  backupsRestoreBtn: string;
  backupsRestoreConfirmTitle: string;
  backupsRestoreConfirmBody: string;
  backupsRestoredToast: string;
  backupsRemovedToast: string;
  batchDeleteConfirmTitle: string;
  batchDeleteConfirmBody: string;
  batchDeleteConfirmOk: string;
  detailToolsUnsupportedHint: string;
  importConflictModalTitle: string;
  importConflictDesc: string;
  importConflictKeepBtn: string;
  importConflictKeepDesc: string;
  importConflictReplaceBtn: string;
  importConflictReplaceDesc: string;
  importConflictRenameBtn: string;
  importConflictRenameDesc: string;
  importConflictLibraryHeading: string;
  importConflictFoundHeading: string;
  callsRouterTitle: string;
  callsRouterSubtitle: string;
  callsRouterOn: string;
  callsRouterOff: string;
  callsRouterDown: string;
  callsRouterDownHint: string;
  callsRouterPort: string;
  callsRouterPortApply: string;
  callsRouterPortHint: string;
  callsRouterPortInvalid: string;
  callsRouterSavedToast: string;
  callsRouterSyncWarning: string;
  callsCopyUrl: string;
  callsUrlCopied: string;
  callsRoutedCount: string;
  callsPeriod24h: string;
  callsPeriod7d: string;
  callsPeriod30d: string;
  callsRefresh: string;
  callsClear: string;
  callsClearConfirmTitle: string;
  callsClearConfirmBody: string;
  callsClearConfirmOk: string;
  callsClearedToast: string;
  callsStatCalls: string;
  callsStatFailed: string;
  callsStatP50: string;
  callsStatP95: string;
  callsP50Hint: string;
  callsP95Hint: string;
  callsRateSuffix: string;
  callsDeltaPrefix: string;
  callsDeltaFlat: string;
  callsSeriesTitle: string;
  callsSeriesEmpty: string;
  callsLegendOk: string;
  callsLegendFailed: string;
  callsServersTitle: string;
  callsServersEmpty: string;
  callsFailuresTitle: string;
  callsFailuresEmpty: string;
  callsCallsSuffix: string;
  callsFailedSuffix: string;
  callsNever: string;
  callsJustNow: string;
  callsMinutesAgo: string;
  callsHoursAgo: string;
  callsDaysAgo: string;
  callsToolsEmpty: string;
  callsRecentCalls: string;
  callsEmptyRouterOffTitle: string;
  callsEmptyRouterOffBtn: string;
  callsEmptyNoRoutedTitle: string;
  callsEmptyRouteAllBtn: string;
  callsEmptyNoCompatibleHint: string;
  callsEmptyTitle: string;
  callsEmptyBody: string;
  callsRouteToggle: string;
  callsRouteOn: string;
  callsRouteOff: string;
  callsRouteHint: string;
  callsRouteHintNoPort: string;
  callsRouteSseHint: string;
  callsRouteSavedToast: string;
  callsRouteAllSavedToast: string;
  callsRouteBadge: string;
  callsRouteBadgeTip: string;
  callsRouteRouterOff: string;
  enableRouterNowBtn: string;
}

const ZH: McpDictionary = {
  tabManaged: "服务",
  tabStore: "商店",
  tabProject: "项目",
  tabCalls: "监控",
  searchManaged: "搜索服务名或命令…",
  searchStore: "搜索商店、GitHub 仓库、npm/pypi 包名…",
  btnPaste: "粘贴配置",
  btnNew: "添加",
  btnMore: "更多操作",
  btnSync: "立即同步全部",
  btnProbe: "测试连接",
  probing: "测试中…",
  probingShort: "测试中",
  countSuffix: "个服务",
  pausedLabel: "已暂停",
  activeLabel: "启用中",
  unmanagedSubtitle: "导入后交由 SkillStar 统一同步，原配置文件中的注释与其它服务保持完整。",
  adoptAllBtn: "全部导入",
  adoptBtn: "导入",
  dropFoundBtn: "移除",
  warningsTitle: "同步提醒",
  warningsRetrySync: "重试同步",
  emptyManagedTitle: "还没有已管理的 MCP 服务",
  emptyManagedBody: "可以从内置商店一键安装，或点击右上角「添加」直接粘贴配置或手动填写。",
  emptyStoreBtn: "逛内置商店",
  emptyAddBtn: "添加服务",
  noMatchTitle: "没有匹配的 MCP 服务",
  statusFilterAll: "全部",
  statusFilterActive: "启用中",
  statusFilterPaused: "已暂停",
  detailCommand: "启动命令",
  detailUrl: "服务地址",
  detailConnectionTitle: "连接与路由",
  detailEnvCount: "环境变量",
  detailHeadersCount: "请求头",
  detailToolsEmpty: "该服务未声明任何工具",
  detailEdit: "编辑配置",
  detailSyncSummary: "已同步 {n} 个智能体",
  deleteConfirmTitle: "删除 MCP 服务",
  deleteConfirmBody: "仅移除 SkillStar 写入各智能体的同名条目，绝不删改注释或其它自有配置。",
  deleteConfirmOk: "确认删除",
  storeOnlineToggle: "联网搜索",
  storeOnlineHint: "同步搜索官方 MCP Registry、GitHub 与 PyPI",
  storeFeatured: "精选",
  storeInstalled: "已添加",
  storeInstall: "安装",
  storeSetupBadge: "需配置",
  storeSignInBadge: "需登录",
  storeEmpty: "没有找到匹配的商店服务",
  storeTryOnlineBtn: "开启联网搜索试试",
  storeInstallModalTitle: "安装 MCP 服务",
  storeNameLabel: "本地服务名",
  storeAgentsLabel: "同步到智能体",
  modalEditTitle: "编辑 MCP 服务",
  modalNewTitle: "添加 MCP 服务",
  addModePaste: "粘贴配置",
  addModeManual: "手动填写",
  modalAdvancedToggle: "高级选项",
  modalPasteTitle: "粘贴 JSON / CLI 命令导入",
  modalPasteHintText: "直接粘贴 mcpServers JSON、JSONC 片段、claude mcp add 或 npx / uvx 启动命令，自动识别填入。",
  modalPastePlaceholder:
    "粘贴 mcpServers JSON、JSONC 片段、claude mcp add 命令或 npx/uvx 启动命令…",
  modalPasteParseBtn: "解析并继续",
  modalPasteDetected: "已自动识别格式：",
  modalNameLabel: "服务名称",
  modalTransportLabel: "传输协议",
  modalCommandLabel: "可执行命令",
  modalArgsLabel: "参数（空格或换行分隔）",
  modalEnvLabel: "环境变量（每行 KEY=VALUE，支持 ${VAR}）",
  modalUrlLabel: "端点 URL",
  modalHeadersLabel: "HTTP 请求头（每行 Key: Value）",
  modalTimeoutLabel: "启动超时秒数（可选，Codex）",
  modalSaveBtn: "保存并同步",
  projectTitle: "项目配置片段",
  projectCountBadge: "包含 {n} 个已启用服务",
  projectSubtitle: "保存到项目根目录对应路径即可，SkillStar 不会修改你的工程文件。",
  projectCopyBtn: "复制配置",
  projectCopied: "已复制",
  projectGoServersBtn: "前往服务列表",
  syncDoneToast: "已完成无损同步",
  adoptedToast: "已导入到 SkillStar",
  adoptedAllToast: "已导入 {n} 个服务",
  savedToast: "MCP 配置已保存并同步",
  removedToast: "已安全移除服务",
  removeFoundToast: "已从原配置移除",
  removeFoundFailedToast: "未能移出原配置，详见同步提醒",
  storeInstalledToast: "已安装并同步到智能体",
  sortAsc: "A→Z",
  sortDesc: "Z→A",
  selectBtn: "批量管理",
  cancelSelectBtn: "退出批量管理",
  unprobedLabel: "未测试",
  probeFailedLabel: "连接失败",
  toolsUnit: "个工具",
  libraryTitle: "服务列表",
  foundLabel: "发现已有服务",
  foundExpand: "展开",
  foundCollapse: "收起",
  foundAgentsPrefix: "来自",
  foundMoreAgents: " 等",
  foundEmptyHint: "没有匹配的未导入条目",
  agentBlockTitle: "同步到智能体",
  agentScopeInstalled: "仅已装",
  agentScopeAll: "全部 {n}",
  agentShowAll: "查看全部 {n} 个智能体",
  agentShowInstalled: "收起未安装智能体",
  agentSearch: "搜索智能体…",
  agentAllOn: "全选",
  agentAllOff: "清空",
  agentEnabledSuffix: "已开启",
  agentNoMatch: "没有匹配的智能体",
  agentAbsentTag: "未安装",
  toolsSectionTitle: "工具",
  rowAgentsNone: "未分配智能体",
  rowAgentToggleTip: "点击开启或关闭 {name}",
  copyCommand: "复制",
  copiedToast: "已复制命令",
  detailPausedNotice: "已暂停：不会同步写入任何智能体",
  batchSelectedCount: "已选",
  batchEnable: "启用",
  batchPause: "暂停",
  batchDelete: "删除",
  batchSelectAll: "全选",
  batchClear: "清空",
  batchDoneBtn: "完成",
  storeFilterAll: "全部",
  storeFilterFeatured: "精选",
  storeFilterStdio: "本地",
  storeFilterRemote: "远程",
  storeOnlineLabel: "联网搜索",
  libraryProbeAll: "检测全部连通性",
  discoveryLosslessHint: "保留原注释与其它配置",
  detailAgentConflict: "当前传输协议与该智能体不兼容",
  detailUnprobedHint: "点击测试连接以检查服务并管理可用工具",
  detailCopyCode: "复制",
  detailCopied: "已复制",
  projectSelectAgent: "目标客户端",
  projectEmpty: "暂无已启用的 MCP 服务。请先在「服务」中启用至少一个服务。",
  storeRequiredFieldError: "请填写必填项：",
  storeNoAgentsNotice: "本机暂未检测到已安装的智能体，请展开全部智能体并至少选择一个目标。",
  storeNoAgentsBlocked: "请至少选择一个目标智能体，避免安装成未分配服务。",
  storeAlreadyInstalledHint: "该商店服务已添加，已为你打开现有配置。",
  storeCloneBtn: "安装另一个副本",
  storeOpenExistingBtn: "打开已有服务",
  storeInstallRequiredTag: "必填",
  validationNameRequired: "服务名称不能为空",
  validationCommandRequired: "Stdio 服务必须填写启动命令",
  validationUrlRequired: "远程服务必须填写有效的 URL",
  validationUrlInvalid: "服务地址必须以 http:// 或 https:// 开头",
  validationArgsUnterminatedQuote: "启动参数中存在未闭合的引号",
  validationEnvFormat: "环境变量格式无效（应为 KEY=VALUE）：",
  validationHeaderFormat: "请求头格式无效（应为 Key: Value）：",
  validationTimeoutInvalid: "启动超时秒数必须为大于 0 的数字",
  btnBackups: "配置备份与恢复",
  backupsModalTitle: "配置备份与恢复",
  backupsSubtitle: "每次无损写入前自动保留最近 40 份原配置；新文件首次创建前会记录空文件标记。",
  backupsEmpty: "暂无配置备份记录",
  backupsAbsentBadge: "新建前不存在",
  backupsSnapshotBadge: "已有快照",
  backupsRestoreBtn: "恢复",
  backupsRestoreConfirmTitle: "恢复配置备份",
  backupsRestoreConfirmBody: "将按该备份还原目标配置文件（若标注「新建前不存在」则会删除该新建文件）。当前文件会先自动备份。",
  backupsRestoredToast: "已从备份恢复配置文件",
  backupsRemovedToast: "已按新建前状态移除配置文件",
  batchDeleteConfirmTitle: "批量删除 MCP 服务",
  batchDeleteConfirmBody: "确定删除已选中的 MCP 服务吗？仅移除 SkillStar 写入各智能体的条目，绝不删改注释或其它自有配置。",
  batchDeleteConfirmOk: "确认批量删除",
  detailToolsUnsupportedHint: "以下已启用智能体不支持按工具禁用（同步时将跳过）：",
  importConflictModalTitle: "发现同名服务配置冲突",
  importConflictDesc: "库中已存在同名但配置不同的 MCP 服务，请选择导入方式：",
  importConflictKeepBtn: "保留库中配置",
  importConflictKeepDesc: "不覆盖现有配置，只把这个客户端加入同步列表",
  importConflictReplaceBtn: "使用发现配置覆盖",
  importConflictReplaceDesc: "用从客户端读取到的配置替换库里的同名服务",
  importConflictRenameBtn: "保留两者，另存为副本",
  importConflictRenameDesc: "保留现有服务，并把发现的配置另存为新名字",
  importConflictLibraryHeading: "当前库中配置",
  importConflictFoundHeading: "客户端上发现的配置",
  callsRouterTitle: "本地路由器",
  callsRouterSubtitle: "统一由本地端点转发 MCP 请求，密钥与请求头留在 SkillStar",
  callsRouterOn: "运行中",
  callsRouterOff: "未开启",
  callsRouterDown: "未响应",
  callsRouterDownHint: "端口可能被占用或服务尚未就绪",
  callsRouterPort: "端口",
  callsRouterPortApply: "应用",
  callsRouterPortHint: "范围 1024–65535；修改后会同步更新智能体配置",
  callsRouterPortInvalid: "端口必须在 1024–65535 之间",
  callsRouterSavedToast: "路由器设置已保存",
  callsRouterSyncWarning: "路由器设置已保存，但智能体配置同步失败",
  callsCopyUrl: "复制端点",
  callsUrlCopied: "已复制端点",
  callsRoutedCount: "已接入 {n} 个服务",
  callsPeriod24h: "24小时",
  callsPeriod7d: "7天",
  callsPeriod30d: "30天",
  callsRefresh: "刷新",
  callsClear: "清空记录",
  callsClearConfirmTitle: "清空调用记录",
  callsClearConfirmBody: "将删除本机保存的全部 MCP 路由调用记录（含上一代日志），此操作无法撤销。",
  callsClearConfirmOk: "确认清空",
  callsClearedToast: "已清空调用记录",
  callsStatCalls: "总调用",
  callsStatFailed: "失败",
  callsStatP50: "中位耗时",
  callsStatP95: "慢请求",
  callsP50Hint: "P50 响应",
  callsP95Hint: "P95 响应",
  callsRateSuffix: "失败率",
  callsDeltaPrefix: "较上期",
  callsDeltaFlat: "持平",
  callsSeriesTitle: "调用趋势",
  callsSeriesEmpty: "该周期内没有调用",
  callsLegendOk: "成功",
  callsLegendFailed: "失败",
  callsServersTitle: "服务明细",
  callsServersEmpty: "该周期内没有服务调用",
  callsFailuresTitle: "失败记录",
  callsFailuresEmpty: "该周期内没有失败调用",
  callsCallsSuffix: "次调用",
  callsFailedSuffix: "次失败",
  callsNever: "从未调用",
  callsJustNow: "刚刚",
  callsMinutesAgo: "{n} 分钟前",
  callsHoursAgo: "{n} 小时前",
  callsDaysAgo: "{n} 天前",
  callsToolsEmpty: "该服务没有按工具拆分的调用",
  callsRecentCalls: "最近调用",
  callsEmptyRouterOffTitle: "开启本地路由器，统一管理并监控 MCP 调用",
  callsEmptyRouterOffBtn: "一键开启路由器",
  callsEmptyNoRoutedTitle: "选择要接入路由器的 MCP 服务",
  callsEmptyRouteAllBtn: "为全部兼容服务开启路由",
  callsEmptyNoCompatibleHint: "暂无可路由的服务（SSE 或已暂停服务仅支持直连）",
  callsEmptyTitle: "当前周期内暂无调用记录",
  callsEmptyBody: "在已同步的智能体中使用 MCP 工具后，这里会自动刷新。",
  callsRouteToggle: "经路由器转发",
  callsRouteOn: "已路由",
  callsRouteOff: "直连",
  callsRouteHint: "开启后写入 http://127.0.0.1:{port}/mcp/<agent>，密钥与请求头留在 SkillStar。",
  callsRouteHintNoPort: "开启后写入本地路由端点，密钥与请求头留在 SkillStar。",
  callsRouteSseHint: "SSE 服务仅支持直连，不经过路由器。",
  callsRouteSavedToast: "路由设置已保存",
  callsRouteAllSavedToast: "已为 {n} 个服务开启路由",
  callsRouteBadge: "路由",
  callsRouteBadgeTip: "智能体经 SkillStar 本地路由器访问该服务",
  callsRouteRouterOff: "路由器尚未开启，开启后才会经本地端点转发",
  enableRouterNowBtn: "立即开启路由器",
};

const EN: McpDictionary = {
  tabManaged: "Servers",
  tabStore: "Store",
  tabProject: "Project",
  tabCalls: "Activity",
  searchManaged: "Search servers or commands…",
  searchStore: "Search store, GitHub repo, npm or pypi…",
  btnPaste: "Paste Config",
  btnNew: "Add",
  btnMore: "More actions",
  btnSync: "Sync All Now",
  btnProbe: "Test Connection",
  probing: "Testing…",
  probingShort: "Testing",
  countSuffix: "servers",
  pausedLabel: "Paused",
  activeLabel: "Active",
  unmanagedSubtitle:
    "Import entries into SkillStar to manage them safely while preserving comments and other configs.",
  adoptAllBtn: "Import All",
  adoptBtn: "Import",
  dropFoundBtn: "Remove",
  warningsTitle: "Sync Notices",
  warningsRetrySync: "Retry Sync",
  emptyManagedTitle: "No MCP servers configured yet",
  emptyManagedBody:
    "Install one-click from the Store, or click Add above to paste a config or set up manually.",
  emptyStoreBtn: "Browse Store",
  emptyAddBtn: "Add Server",
  noMatchTitle: "No matching MCP servers",
  statusFilterAll: "All",
  statusFilterActive: "Active",
  statusFilterPaused: "Paused",
  detailCommand: "Command",
  detailUrl: "Endpoint URL",
  detailConnectionTitle: "Connection & Routing",
  detailEnvCount: "Env Vars",
  detailHeadersCount: "Headers",
  detailToolsEmpty: "Server reported zero tools",
  detailEdit: "Edit",
  detailSyncSummary: "{n} synced",
  deleteConfirmTitle: "Delete MCP Server",
  deleteConfirmBody:
    "Only removes SkillStar-managed entries from agent configs, preserving comments and your own settings.",
  deleteConfirmOk: "Delete",
  storeOnlineToggle: "Online search",
  storeOnlineHint: "Also query MCP Registry, GitHub, and PyPI",
  storeFeatured: "Featured",
  storeInstalled: "Added",
  storeInstall: "Install",
  storeSetupBadge: "Setup required",
  storeSignInBadge: "Sign-in",
  storeEmpty: "No matching servers found",
  storeTryOnlineBtn: "Try Online Search",
  storeInstallModalTitle: "Install MCP Server",
  storeNameLabel: "Local Server Name",
  storeAgentsLabel: "Sync to Agents",
  modalEditTitle: "Edit MCP Server",
  modalNewTitle: "Add MCP Server",
  addModePaste: "Paste Config",
  addModeManual: "Manual Setup",
  modalAdvancedToggle: "Advanced options",
  modalPasteTitle: "Paste JSON / CLI Command",
  modalPasteHintText:
    "Paste mcpServers JSON, JSONC snippet, `claude mcp add ...`, or an `npx` / `uvx` command to auto-fill.",
  modalPastePlaceholder:
    "Paste mcpServers JSON, JSONC snippet, `claude mcp add ...`, or `npx` / `uvx` command…",
  modalPasteParseBtn: "Parse & Continue",
  modalPasteDetected: "Detected format:",
  modalNameLabel: "Server Name",
  modalTransportLabel: "Transport",
  modalCommandLabel: "Command",
  modalArgsLabel: "Arguments (space or newline separated)",
  modalEnvLabel: "Environment (KEY=VALUE per line, supports ${VAR})",
  modalUrlLabel: "Endpoint URL",
  modalHeadersLabel: "HTTP Headers (Key: Value per line)",
  modalTimeoutLabel: "Startup Timeout Seconds (Optional, Codex)",
  modalSaveBtn: "Save & Sync",
  projectTitle: "Project Config Snippets",
  projectCountBadge: "Includes {n} active servers",
  projectSubtitle:
    "Save to this path in your project root. SkillStar never modifies project files directly.",
  projectCopyBtn: "Copy Config",
  projectCopied: "Copied",
  projectGoServersBtn: "Go to Servers",
  syncDoneToast: "Synced all servers",
  adoptedToast: "Imported into SkillStar",
  adoptedAllToast: "Imported {n} servers",
  savedToast: "Saved & synced MCP server",
  removedToast: "Server removed safely",
  removeFoundToast: "Removed from the agent config",
  removeFoundFailedToast: "Could not remove from agent config; see Sync Notices",
  storeInstalledToast: "Installed and synced to agents",
  sortAsc: "A→Z",
  sortDesc: "Z→A",
  selectBtn: "Batch Manage",
  cancelSelectBtn: "Done",
  unprobedLabel: "Unchecked",
  probeFailedLabel: "Failed",
  toolsUnit: "tools",
  libraryTitle: "Servers",
  foundLabel: "Existing servers found",
  foundExpand: "Expand",
  foundCollapse: "Collapse",
  foundAgentsPrefix: "From",
  foundMoreAgents: " and ",
  foundEmptyHint: "No matching discovered entries",
  agentBlockTitle: "Synced Agents",
  agentScopeInstalled: "Installed",
  agentScopeAll: "All {n}",
  agentShowAll: "Show all {n} agents",
  agentShowInstalled: "Show installed only",
  agentSearch: "Search agents…",
  agentAllOn: "All on",
  agentAllOff: "Clear",
  agentEnabledSuffix: "on",
  agentNoMatch: "No matching agents",
  agentAbsentTag: "not installed",
  toolsSectionTitle: "Tools",
  rowAgentsNone: "No agents",
  rowAgentToggleTip: "Toggle {name}",
  copyCommand: "Copy",
  copiedToast: "Copied",
  detailPausedNotice: "Paused: not synced to any agent",
  batchSelectedCount: "selected",
  batchEnable: "Enable",
  batchPause: "Pause",
  batchDelete: "Delete",
  batchSelectAll: "Select All",
  batchClear: "Clear",
  batchDoneBtn: "Done",
  storeFilterAll: "All",
  storeFilterFeatured: "Featured",
  storeFilterStdio: "Local",
  storeFilterRemote: "Remote",
  storeOnlineLabel: "Online search",
  libraryProbeAll: "Check All Connections",
  discoveryLosslessHint: "Preserves comments & other entries",
  detailAgentConflict: "Transport incompatible with this agent",
  detailUnprobedHint: "Test connection to verify health and manage tools.",
  detailCopyCode: "Copy",
  detailCopied: "Copied",
  projectSelectAgent: "Target Agent",
  projectEmpty: "No active servers yet. Enable at least one server in Servers first.",
  storeRequiredFieldError: "Missing required field: ",
  storeNoAgentsNotice:
    "No installed agents detected on this machine. Show all agents and pick at least one target.",
  storeNoAgentsBlocked: "Select at least one target agent before installing.",
  storeAlreadyInstalledHint: "Already added; opened your existing configuration.",
  storeCloneBtn: "Install another copy",
  storeOpenExistingBtn: "Open Existing",
  storeInstallRequiredTag: "Required",
  validationNameRequired: "Server name is required",
  validationCommandRequired: "Command is required for stdio servers",
  validationUrlRequired: "Endpoint URL is required for remote servers",
  validationUrlInvalid: "Endpoint URL must start with http:// or https://",
  validationArgsUnterminatedQuote: "Arguments contain an unterminated quote",
  validationEnvFormat: "Invalid environment line (expected KEY=VALUE): ",
  validationHeaderFormat: "Invalid HTTP header line (expected Key: Value): ",
  validationTimeoutInvalid: "Startup timeout must be a positive number (> 0)",
  btnBackups: "Config Backups",
  backupsModalTitle: "Config Backups & Restore",
  backupsSubtitle:
    "Up to 40 snapshots kept before each write; newly created files record an absent marker.",
  backupsEmpty: "No config backups recorded yet",
  backupsAbsentBadge: "Did not exist",
  backupsSnapshotBadge: "Snapshot",
  backupsRestoreBtn: "Restore",
  backupsRestoreConfirmTitle: "Restore Config Backup",
  backupsRestoreConfirmBody:
    "Restore target config from this snapshot (or remove newly created file for absent markers). Current file is backed up first.",
  backupsRestoredToast: "Restored config from backup",
  backupsRemovedToast: "Removed newly created file per absent backup",
  batchDeleteConfirmTitle: "Delete Selected MCP Servers",
  batchDeleteConfirmBody:
    "Remove all selected MCP servers from the library and withdraw their managed agent entries while preserving comments and your own blocks?",
  batchDeleteConfirmOk: "Delete Selected",
  detailToolsUnsupportedHint:
    "These enabled agents do not support per-tool disable (skipped on sync): ",
  importConflictModalTitle: "Config Conflict Found",
  importConflictDesc:
    "A server with this name already exists in your library with a different config. Choose how to proceed:",
  importConflictKeepBtn: "Keep Existing Config",
  importConflictKeepDesc: "Keep your current setup and add this agent as a sync target",
  importConflictReplaceBtn: "Overwrite With Discovered",
  importConflictReplaceDesc: "Replace the library entry with the config found on this agent",
  importConflictRenameBtn: "Keep Both (Save as Copy)",
  importConflictRenameDesc: "Keep both entries by saving the discovered one with a new name",
  importConflictLibraryHeading: "Current Library Config",
  importConflictFoundHeading: "Discovered on Agent",
  callsRouterTitle: "Local Router",
  callsRouterSubtitle: "One loopback endpoint per agent; secrets and headers stay in SkillStar",
  callsRouterOn: "Running",
  callsRouterOff: "Off",
  callsRouterDown: "Not responding",
  callsRouterDownHint: "Port may be in use or the router is starting",
  callsRouterPort: "Port",
  callsRouterPortApply: "Apply",
  callsRouterPortHint: "1024–65535; changing it rewrites agent configs",
  callsRouterPortInvalid: "Port must be between 1024 and 65535",
  callsRouterSavedToast: "Router settings saved",
  callsRouterSyncWarning: "Router settings saved, but agent config sync failed",
  callsCopyUrl: "Copy endpoint",
  callsUrlCopied: "Endpoint copied",
  callsRoutedCount: "{n} routed",
  callsPeriod24h: "24h",
  callsPeriod7d: "7 days",
  callsPeriod30d: "30 days",
  callsRefresh: "Refresh",
  callsClear: "Clear log",
  callsClearConfirmTitle: "Clear Call Log",
  callsClearConfirmBody:
    "Deletes every recorded MCP router call on this machine (both log generations). This cannot be undone.",
  callsClearConfirmOk: "Clear",
  callsClearedToast: "Call log cleared",
  callsStatCalls: "Total Calls",
  callsStatFailed: "Failures",
  callsStatP50: "P50",
  callsStatP95: "P95",
  callsP50Hint: "median",
  callsP95Hint: "95th percentile",
  callsRateSuffix: "failure rate",
  callsDeltaPrefix: "vs previous",
  callsDeltaFlat: "Flat",
  callsSeriesTitle: "Calls over time",
  callsSeriesEmpty: "No calls in this period",
  callsLegendOk: "OK",
  callsLegendFailed: "Failed",
  callsServersTitle: "Servers",
  callsServersEmpty: "No server calls in this period",
  callsFailuresTitle: "Failure groups",
  callsFailuresEmpty: "No failed calls in this period",
  callsCallsSuffix: "calls",
  callsFailedSuffix: "failed",
  callsNever: "Never",
  callsJustNow: "just now",
  callsMinutesAgo: "{n} min ago",
  callsHoursAgo: "{n} h ago",
  callsDaysAgo: "{n} d ago",
  callsToolsEmpty: "No per-tool calls for this server",
  callsRecentCalls: "Recent calls",
  callsEmptyRouterOffTitle: "Enable the local router to manage and monitor MCP calls",
  callsEmptyRouterOffBtn: "Enable Router",
  callsEmptyNoRoutedTitle: "Choose MCP servers to route through SkillStar",
  callsEmptyRouteAllBtn: "Route All Compatible",
  callsEmptyNoCompatibleHint: "No compatible servers yet (SSE and paused servers stay direct)",
  callsEmptyTitle: "No calls in this period yet",
  callsEmptyBody:
    "Use MCP tools in your synced agents and activity will appear here automatically.",
  callsRouteToggle: "Route via SkillStar",
  callsRouteOn: "Routed",
  callsRouteOff: "Direct",
  callsRouteHint:
    "Agents get http://127.0.0.1:{port}/mcp/<agent>; secrets and headers stay in SkillStar.",
  callsRouteHintNoPort:
    "Agents get the local router endpoint; secrets and headers stay in SkillStar.",
  callsRouteSseHint: "SSE servers stay direct: the router cannot carry them.",
  callsRouteSavedToast: "Routing saved",
  callsRouteAllSavedToast: "Enabled routing for {n} servers",
  callsRouteBadge: "Routed",
  callsRouteBadgeTip: "Agents reach this server through SkillStar's local router",
  callsRouteRouterOff: "Router is off; enable it to route agent calls through the local endpoint",
  enableRouterNowBtn: "Enable Router",
};

export function ms(): McpDictionary {
  return locale() === "en" ? EN : ZH;
}
