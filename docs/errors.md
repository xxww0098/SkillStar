# Error Log

状态：active

记录根因不直观、容易在后续修改或重构时复发的故障模式与自检方式。

## 2026-12-10 - nsh 编桥的那一遍不读仓库的锁文件：rmcp-macros 浮到 3.13.0，三个系统同时编不过

- Symptom: 只改了版本号的提交推上 main，`ci.yml`、`windows-ci.yml` 和 Release 空跑的红在同一步（`Check, test, and build nsh GUI` / `Build nsh GUI bundle`）：`crates/ss-mcp/src/protocol.rs` 里 `#[tool_handler(router = self.tool_router)]` 报 `error[E0425]: cannot find function `reject_cursor` in module `rmcp::handler::server::common``。它前面是一句 `Locking 754 packages to highest Rust … compatible versions`，编的是 `rmcp v3.4.0` 配 `rmcp-macros v3.13.0`。
- Root cause: `nsh check` / `nsh build` 编 Rust 桥分两遍：先按仓库的 `Cargo.lock` `cargo check` 桥（这一遍是绿的），再为统一 feature 生成 `gui/.nsh/rust/hack`（`nsh-app-ss-gui-bridge-hack`）编一遍。第二遍是一次独立的依赖解析（754 个包，仓库锁文件里是 688 个），每个包都取当下最新，与 `Cargo.lock` 无关。根清单把 `rmcp` 钉在 `=3.4.0`，但 rmcp 3.4.0 自己的清单对 `rmcp-macros` 的要求是 `version = "3.4.0"`（即 `^3.4.0`），宏包于是跟着上游走。`rmcp-macros 3.13.0` 在 2026-12-09 22:53（北京时间）发布，它生成的代码调用了 rmcp 3.4.0 里没有的函数。上游发布之后 main 上照样有绿的推送：缓存命中、清单没变的那一轮不重新解析这一遍；第一个动了清单或锁文件的提交才把它翻出来。
- Fix: 根 `Cargo.toml` 的 `[workspace.dependencies]` 加 `rmcp-macros = "=3.4.0"`，开启 rmcp `macros` 特性的 `ss-mcp` 直接依赖它（`workspace = true`）。多出这条要求，不带锁的解析也只能选 3.4.0。仓库锁文件里 `rmcp-macros` 本来就是 3.4.0，带 `--locked` 的构建一个包都没变。
- Files: `Cargo.toml`、`crates/ss-mcp/Cargo.toml`、`Cargo.lock`。
- Self-check: 经 `nsh` 编的桥，依赖版本不受 `Cargo.lock` 约束，钉版本要钉成**直接依赖**，别指望传递依赖的要求或锁文件。动 `rmcp` 或 `rmcp-macros` 的版本时两个一起动。想在本地看那一遍会解析出什么：拷一份不带 `Cargo.lock` 的树，跑 `cargo generate-lockfile --offline`，再 `grep -A1 '^name = "rmcp'`；离线只能看到本机缓存里已有的版本，CI 联网取到的可能更新。红了的日志里认这一句 `Locking … packages`：有它，说明红的是这一遍的解析，不是仓库锁着的依赖。

## 2026-12-08 - 平台门后面的代码，本机 clippy 看不见：零基线第一次在 Linux 上才遇上它们

- Symptom: 推上去的提交本地门禁全绿，Linux CI 红在 clippy 棘轮：`crates/ss-accounts/src/switch/client_restart.rs` 的 `#[cfg_attr(not(target_os = "macos"), allow(dead_code))]` 报 `allow` attribute without specifying a reason。clippy 在第一个出错的 crate 就停了，照着这一处修完再推，Linux 上还会接着红三次：`gui/native/src/quota_shot.rs` 有三处同样的放行；`workbuddy_build_tests.rs` 顶部有一个只有 macOS-only 测试在用的 `use std::path::Path`，在 Linux 上是 unused import；`gui/host/src/lib.rs` 里桌面宿主专用的八个常量与函数，在 Linux 上全是 dead code（那个平台只剩替身 `run`）。
- Root cause: 这些属性和代码都在平台门后面。`not(target_os = "macos")` 的属性在 macOS 上不生效，只有 macOS 用到的东西在 Linux 上没人用；本地门禁跑在 macOS 上，clippy 对它们视而不见，而整个仓库里跑 clippy 的只有 Linux CI（`ci.yml` 的 `test-linux`）。以前棘轮基线是 153，这些警告一直被基线吞着；D-132 把基线降到 0 时只在 macOS 上量过，Linux 视图下的这些是第一次被数。
- Fix: 四处放行都带上 `reason`（`zcode_store.rs` 里只在别的系统上才生效的那一处一并补上，规则是每个 `allow` 都带）；测试里的 `Path` 改成就地写全路径；`gui/host/src/lib.rs` 顶上加一条只在「既不是 macOS 也不是 Windows」时生效的 `allow(dead_code)`，写明理由。
- Files: `crates/ss-accounts/src/switch/{client_restart.rs,workbuddy_build_tests.rs,zcode_store.rs}`、`gui/native/src/quota_shot.rs`、`gui/host/src/lib.rs`。
- Self-check: 动过平台门后面的代码，或动过 clippy 基线，别拿二十分钟的 CI 去试，在 Linux 视图下本地再跑一遍：`git worktree add --detach /tmp/ss-linux-view HEAD`，把没提交的改动拷进去；用脚本把所有 `.rs` 里的 `target_os = "macos"` 换成一个不存在的系统名、`target_os = "linux"` 换成 `"macos"`（两步要经过一个占位符，连着替换会换回去）；往 `gui/host/gen/bundle.js` 写一行非空内容再 `touch` 它（宿主的 build 脚本见到新鲜的 bundle 就不去调 nsh）；在镜像里跑 `cargo clippy --workspace --all-targets --locked`，依赖走共享缓存，一分钟内出结果。镜像里 `unexpected cfg condition value` 是翻判定带出来的，`unused dependency` 是本机 cargo fork 自己的检查（CI 的日志里没有），这两类不算；其余每一条在 Linux 上都是真的。`cfg(windows)` 门后面的代码没有任何 CI 跑 clippy，这份镜像也看不到。完事 `git worktree remove --force /tmp/ss-linux-view`。

## 2026-12-08 - Windows 安装器脚本的两处「差一点」：带语言前缀的自定义消息、被补齐空格的版本信息

- Symptom: Release 空跑的 Windows 腿红在 `Package the Windows installer`：`Error on line 85 in windows-installer.iss: Unknown language name "english"`，ISCC 退出码 2。只改掉这一处，脚本还会在最后一步的终检上误报 `the installer says it is 'SkillStar 0.0.4 …', not 'SkillStar 0.0.4'`。
- Root cause: ① `[CustomMessages]` 里写成了 `english.AddToPath=…`。带语言前缀的消息要求 `[Languages]` 里用 `Name:` 登记过这个语言名，而脚本没有 `[Languages]` 段。② Inno Setup 给自己生成的安装器的版本信息字符串补空格，`[System.Diagnostics.FileVersionInfo]` 读回来的 `ProductVersion` 是 `"0.0.4            "`，与版本号原样比较不相等。两处都只有在 Windows 上才看得出来：本机没有 Windows 环境，Docker 里的 Wine 也没能把 Inno Setup 跑通。
- Fix: ① 自定义消息不带语言前缀（对所有语言生效）。② `windows-installer.ps1` 的两处比较都先 `Trim()`。
- Files: `scripts/release/windows-installer.iss`、`scripts/release/windows-installer.ps1`。
- Self-check: 动过这两个文件，别拿三十多分钟的空跑去试语法。推一个临时分支，带一个只在 `windows-latest` 上跑的小 workflow：用系统自带的 `notepad.exe` 当替身直接调 `ISCC.exe`（runner 自带 Inno Setup 6），再把编出来的安装器当 `-Binary` 把真正的脚本跑一遍，一分钟内出结果；完事删掉分支和它的运行。ISCC 的退出码只有 0（成功，有告警也是 0）、1（参数无效）、2（编译失败）。

## 2026-12-08 - 打包脚本在各处的「差一点」：macOS 的 bash 3.2、dpkg-shlibdeps 要 debian/control、Ubuntu 的 rpmbuild 不认 %license、BSD sed 的 q

- Symptom: 给 Release 写三平台安装包脚本（D-133）时连踩四个坑：macOS 上 `declare -A` 直接报 `arm64: unbound variable`；`dpkg-shlibdeps -O -e<二进制>` 退出码 25、屏幕上什么都没有；Ubuntu 自带的 `rpmbuild` 在 `%license` 上报 `File not found: …/usr/share/licenses/skillstar-<版本>/LICENSE`；GNU sed 的 `{s/…;q}` 在 macOS 的 BSD sed 上报 `extra characters at the end of q command`。
- Root cause: ① macOS 的系统 bash 是 3.2，没有关联数组。② `dpkg-shlibdeps` 即使只用 `-O` 打印，也要先读当前目录的 `debian/control`；我把它排在管道里又丢掉了 stderr，只剩退出码。③ Debian/Ubuntu 打包的 rpm 跟 Fedora 的脚本不同：`%license <路径>` 在那里是从构建目录拷文件，而且打包前会对预编译二进制跑 strip 等 brp 脚本。④ BSD sed 不许 `q` 后面再跟 `}`。
- Fix: ① 脚本只写 bash 3.2 认的语法（`case` 代替关联数组）。② 先在临时目录写一份最小的 `debian/control` 再跑，stderr 一起收进变量，失败时原样打印。③ 用各版本通行的 `%doc LICENSE`，并 `%global __os_install_post %{nil}` 关掉发行版的再处理，包里的二进制和构建出来的一致。④ workflow 里读版本号用 `awk`。
- Files: `scripts/release/{macos-dmg.sh,linux-packages.sh}`、`.github/workflows/release.yml`。
- Self-check: 改完脚本先跑到底再提交。macOS：`scripts/release/macos-dmg.sh <二进制> <版本> arm64 <输出目录>`，再把 `.app` 拷出来、用隔离的 `HOME` 启动一次。Linux：`docker run --platform linux/amd64 … ubuntu:22.04`，装 `dpkg-dev rpm binutils xz-utils` 后跑 `linux-packages.sh`，再到干净的 Debian 和 Fedora 容器里各装一次。Windows 的脚本本机跑不了，走 release workflow 的空跑（`publish` 不勾）。

## 2026-12-08 - clippy 的「测试里可以 unwrap」够不到辅助函数和 test-support 模块：按目标实测，再决定豁免放哪

- Symptom: `clippy.toml` 开了 `allow-unwrap-in-tests` / `allow-expect-in-tests`，以为测试全放行；把 `unwrap_used` 调成 `deny` 后，测试模块里的辅助函数、`#[cfg(any(test, feature = "test-support"))]` 模块、`tests/` 与 `benches/` 下的文件照样报错。反过来按文件名判断「是不是测试」也会数错：`deployment/ownership.rs` 里的测试夹具函数被当成生产代码；ohmyrust audit 则把全部 `*_tests.rs` 当成生产代码，报出几千条。
- Root cause: 这几个选项只认 `#[test]` 函数体和带 `#[cfg(test)]` 属性的项。集成测试 crate 整体在 `cfg(test)` 下编译，但没有那个属性可认；`--all-targets` 会把 dev-dependencies 的 feature 并进 lib 目标，`test-support` 模块于是在「非测试」构建里也被编出来。`clippy::unreachable` 没有对应的 `allow-*-in-tests` 选项（写了报 unknown field name）。
- Fix: 生产口径用只编 lib 与 bin 的命令实测，不以文件名为准。豁免放在够得着的位置并带 reason：crate 根 `#![cfg_attr(test, allow(…))]`、`tests/` 与 `benches/` 每个文件顶部 `#![allow(…)]`、`test-support` 模块自己的 `#[allow]`。口径与命令见 [D-132](./decisions.md)。
- Files: `Cargo.toml`、`clippy.toml`、各 crate 的 `src/lib.rs`、`src/main.rs`、`crates/ss-skills/src/{pack_fixture.rs,test_sandbox.rs,deployment/ownership.rs}`。
- Self-check: `cargo clippy --workspace --lib --bins --locked -- -W clippy::unwrap_used -W clippy::expect_used -W clippy::panic -W clippy::unreachable -W clippy::undocumented_unsafe_blocks -W clippy::allow_attributes_without_reason` 应当一条不报；`bash scripts/internal/check_clippy_ratchet.sh` 不超过基线。新测试文件直接报 `deny` 时，先看它是不是没带文件顶部那条 `#![allow]`。

## 2026-12-08 - 测试里改环境变量：一个测试二进制只能有一把环境锁

- Symptom: 给 `unsafe { std::env::set_var(..) }` 补 `// SAFETY:` 时逐处核对「此刻到底持没持锁」，发现 ss-core 的测试二进制里有两把环境锁（`config::test_env_lock` 与 `infra::path_env::tests` 自己的 `ENV_LOCK`），ss-marketplace 也有两把（`remote::tests::env_lock` 与 `snapshot::tests::LOCK`）；`crates/ss-skills/tests/repo_favorites.rs` 改 `SKILLSTAR_DATA_DIR` 时没拿任何锁。并行跑测试时，两组测试可以同时改进程环境。
- Root cause: 锁是模块私有的 `static`，各模块各建一把、互不相认；守卫类型（`XxxSandbox::new()`）有的自己持锁，有的指望调用方先拿，靠约定不靠结构。
- Fix: 每个 crate 一把锁（ss-core / ss-marketplace / ss-skills / ss-git 的 `test_env_lock`，ss-accounts / ss-app / ss-mcp / gui 的 `ENV_LOCK`），模块里的私锁删掉改成转调；守卫把 `MutexGuard` 存成字段，随守卫一起释放。锁的定义处写明它只保证写不重叠。
- Files: `crates/ss-core/src/{config/mod.rs,infra/path_env.rs}`、`crates/ss-marketplace/src/{lib.rs,remote/tests.rs,snapshot/tests/mod.rs}`、`crates/ss-skills/tests/repo_favorites.rs`。
- Self-check: 在一个 crate 的测试代码里搜 `static [A-Z_]*LOCK` 与 `fn \w*env_lock`，出现第二把环境锁就要并掉。新增守卫先存锁字段，不要让调用方记得先拿锁。

## 2026-12-08 - ohmyrust audit 的 SILENT_ERROR_DROP 只认同一行里的少数几个函数名

- Symptom: audit 报 64 处 `let _ =` 并逐个处理完后，用正则再查，测试外还有 163 处 `let _ =` 丢的是 `kill` / `wait` / `join` / `unlock` / `atomic_write` / `.await` 的结果，审计一条没报。另：把豁免写进 `.ohomyrust/project.json` 后 `waived_count` 一直是 0，audit 不报任何错。
- Root cause: 规则是单行正则，函数名白名单只有 `send` / `write` / `write_all` / `flush` / `remove_file` / `remove_dir_all` / `create_dir_all` / `rename` / `copy` / `set_permissions`，多行调用与 `.await` 也认不出；它的「测试文件」判定同样只认 `tests/` 目录与 `_test.rs` 后缀。目录名是 `.ohmyrust`（技能名前加一个点），当时写成了多一个字母的 `.ohomyrust`，脚本读不到文件就当没有豁免，不报错。
- Fix: 这条以全量正则 + 人工核对为准，audit 只当入口。处理口径见 [D-132](./decisions.md)：传播、`.ok();` 加理由、或记日志。
- Self-check: 在非测试代码里搜 `let _ =`，命中即按 D-132 处理。改了 `.ohomyrust/project.json` 后看 audit 输出的 `waived_count` 是不是跟着变；一直是 0 先用字节核对目录名。

## 2026-12-08 - Antigravity 卡片报「You do not have a valid license (#3501)」：同一句话盖着两种情况，卡上写的还不是真原因

- Symptom: 账号页三张 Antigravity 卡是红的，写着同一句 `usage unavailable: antigravity retrieveUserQuotaSummary: HTTP 403 { … "You do not have a valid license of this product…" (#3501) }`，同一屏另一张 Ultra 账号读数正常。看着像「这几个账号没有 Antigravity 权限」，实际是两种情况共用一句回答：其中一个是 SkillStar 自己的请求形状错了（纯免费档账号，上游有额度可读），另外两个才是账号侧的事（Google 要求先验证账号）——而上游早就把原因和验证链接给了，只是没到卡上。
- Root cause: 三处叠在同一张卡上。① [`antigravity_parse.rs`](../crates/ss-accounts/src/usage/fetch/antigravity_parse.rs) 把消费者账号的占位项目 `aicode-consumers` 一律当成「不是项目」剔掉。拿它判「要不要建项」是对的（它不是资源项目），可额度请求体跟着也成了 `{}`：纯免费档（`paidTier.id = free-tier`，Antigravity Starter Quota）不带项目问 `retrieveUserQuotaSummary`，被按「没有 license」拒（403 `SUBSCRIPTION_REQUIRED`，#3501），带上占位项目就是 200；付费档带不带都 200，所以只有免费账号红。「能不能拿来建项」和「要不要写进请求体」是两个问题，当时当成了一个。② `loadCodeAssist` 回答里的 `ineligibleTiers[]`（带 `reasonCode` / `reasonMessage` / `validationUrl`…）从来没读过。账号一档都没有时（既没有 `currentTier` 也没有 `paidTier`），解析器把 `allowedTiers` 里的默认档当成 plan，照常去 `onboardUser`、再问额度，把那句通用回答抄到卡上——上游其实在第一步就把原因（`VALIDATION_REQUIRED`）和验证链接给了。③ `onboard_attempted` 只在读取成功时随快照落盘：建过项之后那一次读取失败，标记落不了盘，下个刷新周期再建一次、再失败一次。
- Fix: ① 两件事分开判：`response_project` 只认资源项目（仍剔除占位），`serving_project` 管额度请求体里写谁——`loadCodeAssist` 点名的项目照带，占位项目也是；它没点名才是建出来的那个或 `{}`。端点地址改成 [`antigravity.rs`](../crates/ss-accounts/src/usage/fetch/antigravity.rs) 里 `fetch_from` 的参数（测试不再动进程级环境变量）。② 一档都没有且 `ineligibleTiers` 带原因时不建项、不问额度，以 `UsageError::ActionRequired` 交回（`antigravity: <reasonCode>: <reasonMessage>`；`validationUrlLinkText` 与 `validationUrl` 一起在才带 `action`）。账号层照 `Unreadable` 收场（不置 reauth、记诊断快照），另把入口记进 `UsageSnapshot.action`；卡片在错误原因下面画一枚按钮打开链接。③ 新增 `UsageError::Learned`：建项之后失败时，把学到的 `provider_state` 随失败交回，`refresh_record_with` 与 `verify_usage` 先落盘再按被包的那种失败收场。按变体下结论的地方（转 `AccountError`、取 `action()`、判原因记不记到卡上）一律经 `UsageError::cause()` 看被包的那一种：第一版 `verify_usage` 直接 match 最外层，包着的 403 在粘贴/导入那一刻不记原因，要等下一次刷新才补上。契约见 [Usage](features/usage/README.md) 与 [Accounts](features/accounts/README.md)。
- Files: `crates/ss-accounts/src/usage/{error.rs,snapshot.rs,fetch/antigravity.rs,fetch/antigravity_parse.rs,fetch/antigravity_tests.rs,fetch/antigravity_flow_tests.rs}`、`crates/ss-accounts/src/{service.rs,service_tests.rs,error.rs}`、`gui/src/pages/accounts/{types.ts,logic.ts,meters.tsx,views.tsx,accountGrid.test.tsx,accounts.test.host.tsx}`、`crates/ss-accounts/tests/fixtures/antigravity/` 下的 `load_code_assist_{starter_quota,validation_required}.json` 与 `quota_summary_{starter_quota,refused_without_project,refused_validation_required}.json`。
- Self-check: `cargo test -p ss-accounts --locked`。钉住三件事：`antigravity_flow_tests` 的 `a_free_account_is_asked_about_the_placeholder_project_and_reads`（按令牌分账的本地假上游，断言汇总请求体就是 `{"project":"aicode-consumers"}`）、`an_ineligible_account_stops_at_load_and_reports_the_step`（只发了 `loadCodeAssist` 一个请求）、`a_failed_read_hands_back_the_attempt_so_the_record_remembers_it`；`service_tests` 的 `a_paste_of_an_ineligible_account_keeps_the_reason_and_the_step`、`a_read_that_fails_after_trying_to_onboard_is_remembered_with_the_failure`、`a_paste_whose_read_fails_after_trying_to_onboard_keeps_the_reason`、`a_step_leaves_the_card_once_the_read_no_longer_ends_in_it`；`usage::error` 的 `a_step_survives_the_wrapper` 与 `a_failure_that_learned_state_keeps_the_reason_it_wraps`。界面：`nsh test gui/src/pages/accounts/accountGrid.test.tsx` 的 `a step the provider links to a quota failure reaches the card with it, opens the link, and leaves with it`（入口到了卡上才有按钮、按下打开的就是上游那条链接、入口走了按钮跟着走；这一页只留这一张卡，入口来了卡长高 22 以上、走了收回原高）。变异验证（2026-12-08，对着最后的代码）：Rust 九处各拿掉一次，对应用例都红——额度请求体不带 `loadCodeAssist` 点名的项目、拿掉一档都没有的判定、失败不包 `Learned`、刷新不落盘学到的状态、刷新时留着旧入口、导入丢掉入口、导入按最外层判原因记不记到卡上、`action()` 不看穿包装、转 `AccountError` 不拆包装；界面三处——读数比较去掉 `action` 那一列、按钮不画、卡高签名去掉 `action`。第三处第一轮**存活**：行高靠 `onLayout` 量自然高度，行有 `minHeight` 钉着，内容变矮时量不出来，只能靠签名变化让旧量测作废——可原场景里旁边那张正常卡更高，按钮装得下、行高不变，测试只断言了按钮消失；把场景改成这一页只留待验证卡、再断言「长了又收回」才红。真实形状由上面五份 fixture 钉住（2026-12-08 只读探针抓的，`plt` 令牌脱敏）。排查同类问题的顺序：一句通用的「没有 license / 没权限」先别下结论，对着同一个账号把 `loadCodeAssist` 的原回答与额度请求并排看——`ineligibleTiers` 有内容是账号侧要先办的事，请求体换一种写法回答就变了的是请求形状问题。抓 fixture 的探针在进程内解密账号库的令牌，只调 `loadCodeAssist` / `retrieveUserQuotaSummary`，不调 `onboardUser`、不拿 refresh token 换令牌。
- 没验证的：「纯免费档都要带项目」只有 1 个样本（一个 `free-tier` 账号），别的免费形态没见过；官方客户端在什么条件下建项没核实（只确认它的二进制里没有 `aicode-consumers` 字面量），上面「占位项目照带」依据的是真实回答的 A/B，不是它。一档都没有的账号是不是都带 `ineligibleTiers`：只见过待验证这一种；不带的仍会落成那句通用回答，只是不再反复建项。按钮只在网格卡片上画，紧凑视图、列表视图与托盘额度下拉窗不画。界面没在跑着的应用里看过：从这份工作树构建的实例在后台刷新后，账号库里的读数已经是上面的结果（`free-tier` 那张 `usage.error` 清空，两张待验证的换成 `VALIDATION_REQUIRED` 那一句），卡上的原因与按钮本身只在对着假桥的无头测试里验过。

## 2026-12-07 - 工具栏来源/排序筛选菜单跑到窗口左上角 `(0, 0)` 盖住红绿灯

- Symptom: 点击「我的技能」工具栏来源筛选（`my-skills-origin-trigger`）或切换作用域后展开菜单，弹层跑偏到窗口左上角 `(0, 0)` 遮挡 macOS 红绿灯，而不是锚定在触发钮下方。
- Root cause: 两处叠加导致：① `PageBar` 在 JSX 表达式里多次读取 `props.titleExtras`（2×）、`props.search`（3×）与 `props.filters`（3–4×）——在 `nsh` 中 JSX prop 会编译成属性 getter，每次读取都会重新求值数组/条件分支并生成一套从未挂载到 DOM 树的孤立（detached）节点树与 `ref` 回调；② `originMenu.tsx` 与 `sortMenu.tsx` 把 `menuOpen` 和 `triggerRef` 放成模块级 `signal`，当 `showOriginMenu()` 或 `scope()` 变化触发 `nsh-core` 重排 observer 顺序后，孤立副本写入的 detached `ViewRef` 覆盖了模块级 `triggerRef`。真正打开 `<Overlay anchor={triggerRef()}>` 时，`Core::measure(id)` 对不在树中的节点返回 `None`，`Core::overlay_origin` 只能回落到 `frame.origin` 即 `(0, 0)`。
- Fix: ① 在 [`gui/src/chrome/toolbar.tsx`](../gui/src/chrome/toolbar.tsx) 的 `PageBar` 内用 `computed(() => props.titleExtras)` / `computed(() => props.search)` / `computed(() => props.filters)` 各自只求值一次，并把 `search` / `filters` 渲染改为单次 `<If>` 挂载；② 将 `originMenu.tsx` 与 `sortMenu.tsx` 的 `menuOpen`、`triggerRef` 收回组件实例内部，与其他页面锚定菜单一致。
- Files: `gui/src/chrome/toolbar.tsx`、`gui/src/pages/my_skills/{originMenu.tsx,sortMenu.tsx,toolbarLayout.test.ts}`。
- Self-check: `nsh test gui/src/pages/my_skills/toolbarLayout.test.ts`（`origin and sort menus stay anchored below their triggers before and after switching scope` 在修复前复现 `panel.x = 0` 失败，修复后前后两次都精确贴在触发器下方 `offset = 6` 处）。任何接收 JSX / `JSX.Element[]` props 的共用壳组件不得重复读取 getter prop，须用 `computed()` 缓存；弹层 `triggerRef` 与 `menuOpen` 禁止设为模块级全局 `signal`。

## 2026-12-07 - 额度下拉窗一点卡片就收起，拖不动顺序

- Symptom: 账号额度弹出窗的卡片标题上已经有拖动手柄，按下去窗口立刻淡出收起，顺序没变。侧栏同一份顺序可以拖。
- Root cause: 面板是不激活应用的 `NshPanel`（后台用 `show()`，不 `focus()`）。在它上面按下时，AppKit 会让它成为 key 再马上辞去，`Window.onFocusChange({ focused: false })` 把这次失焦当成「用户离开」调用了 `closeTrayQuotaPopover`。外点监听本来就不会收面板自身上的按下；收起发生在失焦这条路上，所以无头测试里的 `app.drag` 看不出来。
- Fix: 外点监听在判定「点在面板里」（光标或事件落点在面板框内，或事件窗口就是 `NshPanel`）时记下这一下。随后约 400ms 内的失焦不再收起。点面板外面、切回 SkillStar、Escape 这几条收起不动。
- Files: `gui/native/src/popover_dismiss.rs`、`gui/native/src/facades/settings.rs`、`gui/src/shell/trayQuotaWindow.tsx`。
- Self-check: `cargo test -p ss-gui-bridge --locked blur_guard_covers_the_press_and_then_expires`（守卫窗口过期会红）；`nsh test gui/src/pages/accounts/quotaPopover.test.tsx`（标题拖动仍改同一份顺序）。真机：别的 App 在前面时按 ⌥⇧Q 打开额度窗，按住第一张卡的标题往下拖，窗口留在屏幕上，松手后侧栏顺序跟着变。不要把 macOS 后台呈现改回 `focus()`，也不要拿掉外点监听。
- 没验证的：这次改完没有在用户正在跑的那个进程里复验（运行中的二进制要重启才换上）。无头测试覆盖不了 `NSEvent` 监听和非激活面板的失焦。

## 2026-12-07 - 长截图把弹出窗整个撑开又缩回，图里还带着账号身份：截图状态搬进一扇从不显示的后台窗

- Symptom: 点「分享长截图」，用户正看着的弹出窗先被撑到全高（比屏幕还高）、拍完再缩回，肉眼看得见地拉一下；没开隐私开关时，分享出去的长图带着每一家的用户名 / 邮箱。
- Root cause: 截长布局（`capturing`）挂在用户正在看的那一扇弹出窗上，而 nsh 没有「视图转图片」的接口，出图只能对某个窗口的 `contentView` 做 `cacheDisplayInRect`——要拍全，就得先让在屏的那扇窗长到全高。身份打码只跟着 `privacyMode`，截图没有自己的口径。
- Fix: ① 截图状态搬进一扇按需挂载的后台截图窗 `<Window id="quota-shot">`（[`gui/src/shell/trayQuotaShotWindow.tsx`](../gui/src/shell/trayQuotaShotWindow.tsx)），窗里是同一枚面板的截长模式，弹出窗不再切布局。`hide()` 只是 `orderOut`：视图树照常挂载、布局、绘制（nsh 的出视判定只看视图与祖先有没有被隐藏，不看窗口在不在屏），所以隐藏窗拍得到、拍得全。② 这一扇必须在 `ref` 回调里同步 `hide()`（与弹出窗的静默预热同一做法）：nsh 的新窗口在第二批布局落地时就 `orderFront`（另有 250ms 兜底），不赶在首帧前藏好，屏幕上会闪一块。③ 就绪不能数帧：窗口是按需开的，`sizeToContent` 的撑高要走「量内容 → `SetContentSize` → 原生回报」一轮；判据定成面板量到的高度与 `WindowRef.state()` 的内容区高度**相等**（第一版写成「不小于」：内容比窗口初始高度矮时立刻放行，全靠后面那一帧兜底才没在底部多出一截空白）。④ 截长模式一律按隐私模式画（`masked` 在 `capturing` 下恒真），不看也不动用户的隐私开关。⑤ 原生按窗口标题认截图窗（`SHOT_WINDOW_TITLE` ↔ `QUOTA_SHOT_WINDOW_TITLE`，两处常量要对上）；找弹出窗给分享面板当锚时排除这个标题。
- Files: `gui/src/shell/{trayQuotaShotWindow.tsx,quotaLongShot.ts,trayQuotaWindow.tsx,residentWindow.ts}`、`gui/src/pages/accounts/quotaPopover.tsx`、`gui/native/src/{quota_shot.rs,facades/quota_shot.rs}`、`gui/src/shell/quotaLongShot.test.ts`、`gui/src/pages/accounts/{quotaPopover.test.tsx,quotaPopover.test.host.tsx}`、`docs/features/accounts/README.md`。
- Self-check: `nsh test gui/src/shell/quotaLongShot.test.ts`（后台窗就绪、截图、剪贴板、分享面板都换成假实现：`the picture waits for the background window to be laid out` 与 `the background window goes down once the picture is taken, before the share sheet answers` 锁截图窗何时挂何时收，其余锁顺序、失败组合、平台不支持与重入）；`nsh test gui/src/pages/accounts/quotaPopover.test.tsx`（`capture mode hides every account identity, whatever the privacy switch says`、`two panels sharing one expanded group expand together, and the capture one masks its rows`）。变异验证：拿掉 `masked` 里的 `if (capturing()) return true`，前一条红；让面板不读共用的 `expandedAgent`，后一条红。真机复核（2026-12-07，macOS，`nsh test --target macos` 加一个临时探针，探针不留）：7 张卡（1218pt 高）与 1 张卡（262pt 高）两种内容连拍 31 轮，`QuotaShot.captureShot()` 张张拍全（同一种内容的 PNG 字节全等），就绪等待 18–87ms；同时用 `CGWindowListCopyWindowInfo` 以每秒约 250 次轮询在屏窗口，没有任何一次读到 340pt 宽的窗口——截图窗从不上屏。重做这个探针的办法：装置里挂 `<QuotaShotWindow open={signal()} />`，把 `open` 置真后 `await waitQuotaShotLaidOut()` 再调 `QuotaShot.captureShot()`，PNG 落盘看。
- 没验证的：真实应用里点按钮走完整条链路——复制到剪贴板、系统分享面板弹出与回报——没在跑着的应用里点过；这两段代码没动，沿用 2026-12-06 的验证范围（见下面「额度弹出窗『分享长截图』的三个坑」一条的「没验证的」），这次新验的只是「后台窗出图」。同类症状（想让某块界面「只为导出而存在」）的排查顺序：先问框架有没有视图转图片；没有就另起一扇窗，别动用户正在看的那一扇；再确认「隐藏」在这一层到底是 `orderOut` 还是拆树——前者拍得到，后者连布局都没有。

## 2026-12-07 - 手抄的「已知答案」把自己写错的 AAD 也钉住了：信封要连认证标签一起，对着对方实现的真实输出比

- Symptom: 照 WorkBuddy 客户端的源码复刻它的 `sym-v1` 信封（AES-256-GCM），Rust 这边「已知答案」测试全绿——密文、`keyId`、`nonce` 都对得上。拿客户端自己的实现（Node）对同一个输入再封一遍，密文相同、`authTag` 却不一样。GCM 下密文相同而认证标签不同，错的只可能是附加认证数据（AAD）。
- Root cause: AAD 的布局里，套件名与算法名带 u32 长度前缀，套件号却是**裸的** u32（客户端的 `encodeUint32(1)`）。我把它写成了长度前缀；更糟的是测试里那份 AAD 字节数组是照自己的理解手抄的，同一个错抄了两遍——测试钉住的是「实现 == 我对协议的理解」，不是「实现 == 客户端」，所以它只会绿。向量常量也是手抄的，十六进制里一个 `k` / `K` 抄错了两次。
- Fix: ① AAD 改成裸 u32；测试里的 AAD 字节照客户端的 `buildAuthenticatedContextAad` 逐字节对写。② 另加一条由**客户端自己的实现**在同一输入上产出的完整信封做已知答案向量，连 `authTag` 一起比。③ 向量由脚本产出后程序化写进测试文件，不手抄。
- Files: `crates/ss-accounts/src/switch/workbuddy_store.rs`、[`workbuddy_store_tests.rs`](../crates/ss-accounts/src/switch/workbuddy_store_tests.rs)
- Self-check: `cargo test -p ss-accounts --locked --lib switch::workbuddy_store`——把 `aad` 里的套件号改回长度前缀，`an_envelope_matches_the_client_s_own_output_byte_for_byte` 立刻变红（2026-12-07 变异验证过）；只比密文不比标签的写法抓不到这个错。同类问题的规矩：逆向出来的加密格式，已知答案必须来自对方实现的真实输出，并且连认证标签（或 MAC）一起比；手抄进测试的中间值（AAD、派生密钥）会把自己的理解也钉成「正确」，不如直接比最终输出。

## 2026-12-07 - 域里一律拒绝的切号，界面上照样给了一枚可点的播放键：四处入口只看「是不是当前」，拒绝还排在白跑一轮刷新之后

- Symptom: 账号页 WorkBuddy CN 的卡上，切换键（`play`）是亮的、带绿色高亮；点下去转一下，弹出红色横幅 `切换: Error: client credential unavailable: SkillStar 不往 WorkBuddy 客户端写登录（…）：… 的登录由 WorkBuddy 自己的凭据保护保管，请在 WorkBuddy 里登录这个账号`。域层测试全绿（`write` 确实拒绝、客户端文件一个字节没动），[D-127](decisions.md#d-127workbuddy-的凭据保护信封不解密切号不写回账号走官方浏览器外链登录) 也写着「点切换会报错」，只是没有人看过它在界面上是什么样。
- Root cause: ① 能力位缺一格。注册表里登录有 `OAuthDispatch.supported`、签到有 `check_in`，唯独切号没有「做不做」这一位：[`switch/workbuddy.rs`](../crates/ss-accounts/src/switch/workbuddy.rs) 的 `write` 无条件拒绝，界面无从得知。② 四处切换入口（卡片三种视图共用的 `AccountActionButtons`、右键菜单、下拉窗备选行的 `play`、主卡的「切换」胶囊）都只看 `serving`——不是当前在役就给切换。WorkBuddy 开着凭据保护时 reconcile 读不到客户端在服务谁，它的每一张卡都不是「当前」，于是张张亮一枚可点的播放键。③ [`service.rs`](../crates/ss-accounts/src/service.rs) 的 `activate_with` 顺序是「先刷新令牌与额度，再写客户端」，拒绝要等到最后一步：一次必败的切换先白跑一轮上游调用（WorkBuddy 的刷新还会轮换 refresh token）。
- Fix: ① 注册表的 `SwitchDispatch` 补 `supported`（WorkBuddy 记 `false`），`Agent::supports_switch()` 与账号行的 `supports_switch` 从它派生，照 `supports_check_in` 的先例。② `activate_with` 经 `switch::check_switchable` 在刷新任何令牌之前就拒绝——拒绝的话还是 `write` 那一句，不在别处再写一份。③ 界面读这一位（判定是 [`logic.ts`](../gui/src/pages/accounts/logic.ts) 的 `canSwitch`）：卡片的切换键留在原位但禁用、转灰，提示点名这家客户端、说去它里面登录换账号；右键菜单不列「切换」；下拉窗主卡不出胶囊、备选行的播放键禁用；`state.activate` 再兜一道。④ `accountViewEqual` 补上这一列。规则落进了 [界面约定](features/frontend/README.md)：域里一律拒绝的动作，界面上不留可点的入口。
- Files: `crates/ss-accounts/src/{agents.rs,lib.rs,service.rs,service_tests.rs,switch/mod.rs}`、`gui/src/pages/accounts/{types.ts,logic.ts,card.tsx,views.tsx,index.tsx,accountContextMenu.ts,quotaPopoverAlternates.tsx,quotaPopoverParts.tsx,state.ts,switchSupport.test.tsx,switchSupport.test.host.tsx}`、`gui/src/services/translation.ts`
- Self-check: `nsh test gui/src/pages/accounts/switchSupport.test.tsx`——把 `canSwitch` 改成恒为真，7 项里 5 项变红（剩下两项是不依赖它的对照）。（2026-12-07 稍后：WorkBuddy 自 [D-130](decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回) 起能切，上面两条域层的测试随之撤掉；`every_agent_can_be_switched` 钉住注册表里现在没有记「切不了」的 agent，新增一家时把它改成点名它的清单。）
- 没验证的：真机上没看过。禁用的切换键、它的提示气泡与下拉窗的呈现只在无头测试里对着假桥验过，没有对着真实的 WorkBuddy 账号开过应用。同类症状的排查顺序：先看域层是不是对这家 agent **无条件**拒绝（注册表里有没有对应的能力位），再看界面的入口读的是状态还是能力，最后看拒绝排在编排的哪一步——排在网络调用之后的拒绝，即使话没错也是在浪费用户的一次点击。
- 后记（2026-12-07）：WorkBuddy 自 [D-130](decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回) 起能切号，本条里 WorkBuddy 的那部分成了历史；「域里一律拒绝的动作，界面上不留可点的入口」这条规则与背后的机制（`SwitchDispatch.supported`、`switch::check_switchable`、界面的 `canSwitch`）保留，目前没有哪家用到。

## 2026-12-07 - 自动签到接入的三个坑：账号视图的新字段被「唯一写口」当成没变丢掉、同名的 .ts 抢在 .tsx 前面被解析、活动列表里带 CLAIMABLE 的不都是签到

- Symptom: 签到的答案明明回来了（假桥的调用计数在涨、成功通知也发了），卡上的读数却停在「今日未签到」、「签到」胶囊也不收，等两秒多都不变。另两处：`import { CheckInRow } from "./checkIn"` 报 `Module "./checkIn" has no exported member 'CheckInRow'`，而文件里明明导出了；Qoder CN 的活动列表顶层 `claimable` 是 `true`、有两条活动的 `claimStatus` 也是 `CLAIMABLE`，照它们判会把「看详情」的活动当成今天还没签。三条都是接自动签到时在测试里撞出来的，没有一条上过真机。
- Root cause: ① 账号状态的唯一写口 `setAccounts` 靠 [`logic.ts`](../gui/src/pages/accounts/logic.ts) 的 `accountViewEqual` 逐列比较来决定「变没变」，并保留没变的行对象引用（`mergeAccountSnapshots` 与 `applyAccountPatches` 都走它）。那张表是写死的一列清单，给 `AccountView` 新加的字段不在里面：只换了新字段的落地被当成「没变」整条丢掉。额度、套餐这些老字段各有测试，新字段一个都没有。② 页面目录里同时有 `checkIn.ts`（纯逻辑）与 `checkIn.tsx`（组件）时，`"./checkIn"` 这个说明符解析到 `.ts`。③ 签到活动的判别键是 `actionType == "CLAIM_BENEFIT"`；`claimStatus` 是每条活动各自的状态，与签到无关的活动也可以是 `CLAIMABLE`；顶层的 `claimable` 那天也是 `true`（签到已经领过，可领的是另外两条），它说的不是「今天的签到还没领」。
- Fix: ① `accountViewEqual` 补上 `supportsCheckIn`、`autoCheckIn` 与 `checkInStateEqual`（数额与原因缺省按空比，不因 `undefined` 与 `null` 的写法算成两种）。之后给签到答案加的列同样要补进去（2026-12-07 的连签 `streak`）：`checkIn.test.tsx` 的写口用例带一节「只换了连签」，拿掉那一列它会红。② 逻辑文件改名 [`checkInFlow.ts`](../gui/src/pages/accounts/checkInFlow.ts)（与 `addFlow.ts` 同一命名法），组件留在 `checkIn.tsx`。③ [`checkin/qoder_cn.rs`](../crates/ss-accounts/src/checkin/qoder_cn.rs) 的 `today` 只认 `CLAIM_BENEFIT`，钉在真实列表的 [`campaigns.json`](../crates/ss-accounts/tests/fixtures/qoder-cn/campaigns.json) 上（同一条列表里两条 `VIEW_DETAILS` 的 `CLAIMABLE` 被忽略）。契约见 [accounts/README.md](features/accounts/README.md#签到每日签到)。
- Files: `gui/src/pages/accounts/{logic.ts,checkInFlow.ts,checkIn.tsx,checkIn.test.tsx,checkIn.test.host.tsx}`、`crates/ss-accounts/src/checkin/{qoder_cn.rs,qoder_cn_tests.rs}`、`crates/ss-accounts/tests/fixtures/qoder-cn/campaigns.json`。
- Self-check: `nsh test gui/src/pages/accounts/checkIn.test.tsx`——`a landed check-in answer counts as a change at the account write gate` 钉比较本身，`pressing check-in … lands the answer` 与列表视图那条钉「按下之后卡上的读数真的换了」；`cargo test -p ss-accounts --locked -- checkin`。排查同类问题：给 `AccountView` 加了字段、动作也回来了、卡却不动，先看 `accountViewEqual` 认不认这一列；页面组件的 import 报「没有导出的成员」，先看同目录有没有同名的 `.ts`。
- 没验证的：领取接口的真实回答没抓到过（见 [accounts/README.md](features/accounts/README.md) 的「验证」），这一条要在真机上第一次领到之后回来补。

## 2026-12-07 - WorkBuddy 签到接入的四个坑：「已签到」的码是 400 + 10001 而不是 1001、设备令牌不是必需的、只拒签到别标成要重新登录、零点后上游还按前一天回答

- Symptom: 照 magpie 与官方客户端 5.12.3 的 `mapCheckinStatus` 接 WorkBuddy 的签到（`1001` 已签 / `1002` 不够格 / `1003` 已结束）会全部落空：今天已签的账号再领一次，上游回的是 **HTTP 400 + `{"code":10001,"msg":"今天已签到，请明天再来"}`**，没有一个码对得上，按「被拒」处理就成了「签到失败」每 30 分钟重试一整天。另外两处顾虑：官方客户端只给签到那两个路径带设备令牌（`X-Device-Token`，图灵 SDK），第三方请求会不会被挡在门外；magpie 见过免费版账号签到回裸 401 而额度照读（它的 `own-app` 结果），照「401 = 登录作废」会把一个登录好好的账号标成要重新登录。
- Root cause: ① 那三个码是旧版客户端的映射，服务端如今在 `/v2/billing/meter/daily-checkin` 上回的是另一个码，而且带着信封回 HTTP 400——本仓库读信封的 `data_of` 只认 2xx，得先认这个码再走信封表。② 设备令牌是尽力而为：官方客户端自己出不来令牌时带 `X-Device-Token-Error` 照发（`buildCheckinHeaders` 加请求拦截器）；2026-12-06 / 12-07 两天用真实账号、不带令牌实测，状态 200、领取进了业务逻辑。③ 「只拒签到」与「登录作废」在签到接口上长得一样（都是 401），只能拿同一条凭据去读一次额度来分辨。④ 上游不说今天的签到到几点为止（`end_time` 是整期活动的结束），「已签」的答案要自己定留到何时；定成「下一个零点」会在零点后踩 magpie 的 #3326——上游这时还按前一天回答「已签」，照它留一整天就漏掉今天。
- Fix: 都在 [`checkin/workbuddy.rs`](../crates/ss-accounts/src/checkin/workbuddy.rs)。① `read_claim` 先认 `code 10001`：它不算失败（这一天的份有了，别的客户端抢在前面），回 `Ok(None)`，编排随后的状态读取把它读成「已签」；其余拒绝才走信封表，带着上游的话。② 不造设备令牌。③ 签到回 401 时再读一次额度汇总（`usage::fetch::workbuddy::summary_readable`）：读得到就只记一次失败并提示去 WorkBuddy 客户端里签，不置 `requires_reauth`。④ `hold_until`：「已签」留到下一个北京时间零点——只用来定何时再问，今天领没领仍由上游说；零点后头半小时里读到的只留到 00:30 整再问一遍。两份真实回答原样落成 [checkin_status.json](../crates/ss-accounts/tests/fixtures/workbuddy/checkin_status.json) 与 [checkin_already_claimed.json](../crates/ss-accounts/tests/fixtures/workbuddy/checkin_already_claimed.json)。契约见 [accounts/README.md](features/accounts/README.md#签到每日签到)。
- Files: `crates/ss-accounts/src/checkin/{workbuddy.rs,workbuddy_tests.rs,mod.rs}`、`crates/ss-accounts/src/usage/fetch/workbuddy.rs`（请求头与账号状态抽成 `headers` / `account_state` / `summary_readable`，签到与额度共用）、`crates/ss-accounts/src/agents.rs`、`crates/ss-accounts/tests/fixtures/workbuddy/checkin_*.json`。
- Self-check: `cargo test -p ss-accounts --locked --lib checkin`。钉住：真实的状态回答读成「已签 +100，留到次日零点」；没签的日子读 `daily_credit`；零点到 00:30 之间只留到 00:30、00:30 整起留到下一个零点；`active` 为假读「没有签到」；`active` / `today_checked_in` 缺了或不是真假值一律不猜；真实的 400 + 10001 不算失败，并且经编排收场成「已签」而不是「失败」；其它拒绝原样带出；签到回 401 而额度还读得到时读成「去 WorkBuddy 客户端里签」而不是登录作废（登录也读不到才是）；没有令牌时不发请求。排查同类问题：签到接口回的码与参照实现写的不一致时，以**真实回答**为准，用探针落成 fixture 再写解析；第三方请求被拒时先看是不是只有这个接口拒、登录本身还作不作数。
- 没验证的：领取成功那一帧（每天都被别的工具先签掉；成功帧按官方客户端与 magpie 的读法取 `data.credit`）、零点后上游滞后多久（我的推断是半分钟左右：magpie 记录 00:00:28 时还答「已签」，而签到包的本期起点落在 00:00:43）、只拒签到不拒登录的账号（分辨逻辑只有单测）。

## 2026-12-06 - 手抄的 fixture 把根层字段抄错位：解析器钉住了一条真实返回里不存在的回退路径

- Symptom: Kiro 额度解析与测试全绿，fixture 也标着「真机核对」，但 fixture 的根层是 `limits: { nextDateReset, overageConfiguration }`，真实返回的根上是 `nextDateReset` / `overageConfiguration`、`limits` 是空数组。解析器的主路径读条目上的 `nextDateReset`，所以线上没出错；错的是「回退根上 `limits.nextDateReset`」那条分支和钉它的用例——它们对着一个不存在的形状。同一份解析器里还留着没在真实返回里见过的到期键（`expiryDate`）。
- Root cause: 抓到真实返回后手抄成 fixture，顺手把两个根层字段归并进了 `limits`；之后解析器的回退分支、模块头注释与 Usage 文档三处互相印证，没有人再拿真实返回对一遍。「fixture 与真实返回一致」只是一句声明，没有机器核对。
- Fix: 只读探针重新抓一次真实返回（不刷新令牌、不写库：`store::get` 读记录、`crypto::decrypt`、GET，身份打码），与 fixture 逐字段比对后校正根层；回退分支改回根上 `nextDateReset`，猜的到期键删掉；加一条钉 fixture 根层形状的用例。用户同日的规则一并落进 [AGENTS.md](../AGENTS.md)：额度的时间只认接口返回，fixture 由真实返回脱敏原样落盘、不手抄。
- Files: `crates/ss-accounts/tests/fixtures/kiro/usage_limits.json`、`crates/ss-accounts/src/usage/fetch/kiro_parse.rs`、`docs/features/usage/README.md`。
- Self-check: `cargo test -p ss-accounts --locked --lib kiro_parse`；把 fixture 的 `limits` 改回嵌套对象，`the_fixture_keeps_the_root_the_way_the_reply_shapes_it` 变红。排查同类问题：解析器里每条回退路径都问一句「哪一次真实返回里见过这个键」，答不上来的删掉。新 fixture 的做法：探针把脱敏后的整份响应落到临时文件，再原样入库。

## 2026-12-06 - SKILL.md 阅读器把阻断引擎读成可用：computed 创建即求值，早于测试桥的替换

- Symptom: 大模型引擎没配模型或密钥时，阅读器本该在正文顶部显示「请先在「设置 → 翻译」…」并且不发起翻译。把 `blocked()` 的读取从普通函数改成模块级 `computed` 之后，提示行不显示，一打开就排了一批翻译（装置计数 `fill:1`）；要等译文开关翻转一次（代数 +1）提示才冒出来。真桥下看不出来，只在注入假桥的无头测试里暴露（原有的 `a blocked engine shows the settings hint and stays quiet` 转红）。
- Root cause: 两件事叠加。① nsh 的 `computed` 在创建那一刻就求值一次，不是惰性的——用计数探针验证过：首次渲染之前 `fn` 已经跑过 1 次——并且只在这一次记下依赖。② [`skillReaderSlot.tsx`](../gui/src/pages/my_skills/skillReaderSlot.tsx) 的 `bridge` 是模块级可换变量：模块加载时是真桥，`SkillReaderHost` 挂载时才换成传入的桥。创建于模块加载的 computed 那一次读到的是真桥的 `blocked()`（读配置文件、不读信号，结果 false），依赖里没有假桥的信号，之后怎么切阻断都收不到通知；只有它读过的 `generation` 变了才重算。换成普通函数后三条阻断用例全绿，这是「改回去就好」的证据；机制本身由上面的独立实验钉住。
- Fix: 桥读取一律走普通函数并用 `generation()` 兜底（`blockedNow()`），不做成 computed。确实要按文档记忆化的 `proseNeeds` 先读 `proseSources()` 再碰桥：加载时 `phase` 是 loading、返回空数组、不触桥，打开时 `phase` 流转之后才带着当前桥重算。`lookupCached` 是按代数作废的普通函数，同理不受影响。同形但至今没出问题的还有 [`readerStyleMenu.tsx`](../gui/src/pages/my_skills/readerStyleMenu.tsx) 的 `currentReaderTheme`（创建于模块加载、读桥、靠 `generation()` 兜底）：没出问题是观察到的现象，原因（测试装置与真桥的默认样式相同）是推断，改它的求值顺序或默认值之前先想清楚。
- Files: `gui/src/pages/my_skills/skillReaderSlot.tsx`、`gui/src/pages/my_skills/skillReader.test.tsx`、`gui/src/pages/my_skills/skillReader.test.host.tsx`。
- Self-check: `nsh test gui/src/pages/my_skills/skillReader.test.tsx`，看三条 `a blocked engine …` 用例；把 `blockedNow` 改回 computed 会以「提示行缺失 + `fill:1`」失败。写任何读桥的派生值之前先问一句：它第一次求值的时候，桥换过了吗。

## 2026-12-06 - 阅读器打开期间发的通知用户看不见：通知带在固定浮层下面

- Symptom: SKILL.md 阅读器里按下翻译、引擎没配好。代码发了一条钉住的错误通知，无头测试断言「通知已发出」通过；可阅读器开着的时候屏幕上什么都没变，用户看到的仍是「点击翻译没错误提示」。
- Root cause: 通知带（[`gui/src/shell/notify.tsx`](../gui/src/shell/notify.tsx) 的 `NoticeBand`）是 `position: "absolute"`、`zIndex: 50`；阅读器浮层是 `position: "fixed"`、`zIndex: 60`。按下后通知确实挂上了——`app.layout("id:notice-row-1")` 为 x 387–813、y 68–110——整个落在阅读器卡片的矩形里（x 80–1120、y 40–760，1200×800 窗口），被卡片盖住；把指针移开后的截图上没有任何通知。这是在一个按 `Shell` 的结构把通知带与阅读器挂成同级兄弟的临时宿主里量的，**没有在真实 `Shell` 里跑过**。另一个容易上当的地方：按下后指针停在翻译按钮上，按钮的悬停提示恰好也是这句话，乍看像通知出来了——截图前先把指针移到别处。
- Fix（只改了阅读器一侧）: 反馈画在卡片里——[`skillReaderSlot.tsx`](../gui/src/pages/my_skills/skillReaderSlot.tsx) 的 `ConfigNotice` / `ConfigErrorBanner`（`skill-md-config-error`），这件事不再发通知。
- 没修的: 通知带本身仍在 fixed 浮层之下。阅读器里原有的「模型拒绝翻译」通知（`translation-model-rejected`）同样要等阅读器关掉才看得见；其它浮层里的通知没有逐个核对。要让通知浮在浮层之上，得把通知带也改成 fixed 并给一个高于浮层的层级，动手前先盘一遍各浮层、菜单和右键菜单的层级。
- Files: `gui/src/pages/my_skills/skillReaderSlot.tsx`、`gui/src/pages/my_skills/skillReader.test.tsx`、`gui/src/pages/my_skills/skillReader.test.host.tsx`。
- Self-check: `nsh test gui/src/pages/my_skills/skillReader.test.tsx` 里两条 `a blocked engine …` 用例断言横幅出现、`fill:0`、`notices:0`。在浮层里加任何通知之前，用 `nsh test --target macos` 截图确认它看得见。

## 2026-12-06 - 周额度条长读成 74% 而标签写 85%：匀速线给倒计时牌让位，条照贴牌的线断开

- Symptom: Antigravity 卡上 `Gemini Models · Weekly` 写 85%、倒计时 6d 15h，条却在倒计时牌左缘（约 74%）处断成两截，右半截几乎看不见，看起来只有 74%；匀速线也停在牌左缘，而不是它该在的位置。同卡的 `· 5h`（72%，线在 32%）没有这个现象。
- Root cause: 线的真实位置 = 剩余时间 ÷ 窗口时长 = 6d 15h ÷ 7d ≈ 94.6%，落在倒计时牌底下（牌占轨道 75.9%–99.6%）。旧实现让线贴到牌左缘（`meterLinePercent` / `meterLineLimit`，≈74.1%），并把「贴住的落点」写进账本；条只认账本，只要落点小于填充占比就在那里切断填充。85% > 74.1% → 填充在 74.1% 处被切开，右段（74.1%→85%）整段压在牌底下，只剩牌上下各 2px 的缩进露出。填充本身没有错（牌上下那两道绿边到 85% 才换成斜纹），错的是切口位置。
- Fix: 线不认牌、牌也不让线：`MeterLine` 只把真实 `at`% 记进账本并画在真实位置，牌叠在它上面盖住它，条照真实线位断开（缺口在牌底下时从牌四周的缩进里透出来）。账本只剩 `lineAt` 一笔，`trackWidth` / `badgeLeft` / `meterLinePercent` / `meterLineLimit` / `METER_LINE_GAP` 一并删掉。画法见 [界面](features/frontend/README.md) 的统一进度条与 [Accounts](features/accounts/README.md) 的匀速进度线。
- 后续（同日）：匀速线改为叠在条上的一条前景色竖线、上下各探出轨道 2px，**不再切条**；切口、账本（`meterLane` / `lineAt`）、第二段填充与 `meterHatchCut` 一并删掉。这一类「条被切断、读起来比标签短」的故障从此没有发生的路径；「线不认牌、牌盖住线」不变。线能探出轨道，靠的是 `Meter` 根节点不再 `overflow: hidden`，圆角裁切移到只包填充与斜纹的内层轨道。
- Files: `gui/src/chrome/meter.tsx`、`gui/src/chrome/meter.test.tsx`、`gui/src/chrome/meter.test.host.tsx`、`gui/src/pages/accounts/usageMeter.tsx`、`gui/src/pages/accounts/usageMeter.test.tsx`、`gui/src/pages/accounts/usageMeter.test.host.tsx`、`docs/features/frontend/README.md`、`docs/features/accounts/README.md`。
- Self-check: `nsh test gui/src/chrome/meter.test.tsx`（`the line rides on top of the bar, stands a little taller than it, and never breaks it`：线高 24、上下各探出 2px，填充一整条；`the line keeps its true position under the badge, which covers it where they overlap`：线在 95% 牌底下时仍画在 95%，条不断开）与 `nsh test gui/src/pages/accounts/usageMeter.test.tsx`（`fresh` 窗口：线在 29.5d/30d ≈ 98.3%，牌左缘在线左边，填充铺满一整条）。无头引擎读得到布局、读不到像素：线探出轨道后是不是真画出来、牌是不是真盖在线上，要在真机平台截图确认（临时探针 `nsh test <文件> --target macos` + `app.screenshot(path)`，跑完即删）。排查同类问题：条长与百分比对不上时先看条是不是在某处断开——断口在牌左缘就说明线在给牌让位，不是数据错。

## 2026-12-06 - Kiro 门户登录等不到回调、换票被拒：门户只回跳固定端口，换票认的是浏览器落地的地址

- Symptom: 「Kiro Portal」登录一直等到超时，浏览器停在门户页回不到本机；回调到了的，换票也被拒；在门户页选 AWS Builder ID 的只看到「回调里没有授权码」。这三种表现是从代码与门户契约推出来的，没有在真机上复现过（开发机没装 Kiro，见 Self-check）。
- Root cause: 门户腿照 Codex 的环回登录写，有四处与门户的实际契约不符。① 监听绑在 OS 随机端口上（`LoopbackServer::bind_with` 的兜底），而门户只把浏览器送回 Kiro IDE 自己监听的那十个端口（`3128 … 53153`），其余端口永远等不到回调。② 授权请求的 `redirect_uri` 带了路径，门户要的是 origin。③ 换票的 `redirect_uri` 沿用了授权请求那一个，而认证服务比对的是浏览器**实际落地的地址**——门户在后面追加了 `?login_option=google|github`。环回层当时把回调压成纯查询参数，落地路径到这一步已经丢了，知道规则也拼不出来。④ 门户页选 AWS 系登录方式时回调本来就不带授权码（只带 `issuer_url` + `idc_region`），下一步是换到设备码腿，旧的「回调里没有授权码」没法让人知道该做什么。另有一处独立缺陷：设备码腿轮询 `/token` 的请求体没带注册的 `clientId` / `clientSecret`。
- Fix: [`loopback.rs`](../crates/ss-accounts/src/oauth/loopback.rs) 的回调改成 `LoopbackCallback { path, query }`（监听与粘贴两扇门同一个形状），新增 `bind_fixed`（只在给定端口里绑，全忙即拒）与 `origin()`；[`kiro.rs`](../crates/ss-accounts/src/oauth/agents/kiro.rs) 的门户腿只绑 `CALLBACK_PORTS`、授权请求报 origin、换票按落地路径 + `login_option` 拼 `redirect_uri`，AWS 系登录方式给出「改选 AWS IdC」的提示，`callbackPort` 指到白名单外直接拒绝；设备码轮询带上注册的 client。顺带一条对所有环回登录生效的规则：不带授权码的回调照样交给流程，但监听页不再显示「登录成功」。契约见 [accounts/README.md](features/accounts/README.md#kiro-两条登录腿的契约)。
- Files: `crates/ss-accounts/src/oauth/loopback.rs`、`crates/ss-accounts/src/oauth/session.rs`、`crates/ss-accounts/src/oauth/mod.rs`、`crates/ss-accounts/src/oauth/agents/{mod.rs,kiro.rs,kiro_tests.rs,codex.rs,antigravity.rs,grok.rs}`、`docs/features/accounts/README.md`。
- Self-check: `cargo test -p ss-accounts --locked -- oauth::`。Kiro 用例逐条钉住：授权请求的 `redirect_uri` 等于监听的 origin 且无路径、端口清单与 `callbackPort` 的取舍、全忙即拒、换票地址随落地路径与 `login_option`、AWS 系登录方式的提示、轮询请求体的四个字段；把缺陷一条条改回去，12 个变异全部有对应用例变红。其中「环回层丢掉回调路径」有个盲点：浏览器落在 `/oauth/callback` 上时缺省路径会盖住它，用例要同时落到 `/signin/callback` 才测得出来。排查同类问题的顺序：登录页跳回来后没动静，先看监听端口在不在对方的回跳清单里；回调到了但换票被拒，把换票用的 `redirect_uri` 与浏览器地址栏逐字对一遍。
- 取证与没验证的（没装 Kiro 时的替代办法）：门户腿的规则取自三份互不相干的实现——cockpit-tools 的 `kiro_oauth.rs`、magpie 的 Kiro 插件、pi-provider-kiro——与 Kiro IDE 回调 URL 的口径，前三者在端口清单、origin 授权、落地地址 + `login_option` 换票三处逐字一致。**两条腿都没有做过真实登录。**用假授权码探测换票端点，`redirect_uri` 无论怎么拼都只回 `{"message":"Bad request"}`，所以「换票要带落地地址与 `login_option`」没有被端点直接证实。设备码轮询缺 `clientId` / `clientSecret` 的后果同样没有用真凭据验证：探测只确认了 AWS `/token` 的表单与 JSON 两种编码都接受（别把「换成 JSON」当成修法），假设备码在各写法下都是 `invalid_grant`，区分不出缺不缺凭据。

## 2026-12-06 - Qoder CN 接入的五个坑：官方 CLI 有两份凭据存储、bundle 字符串是混淆的、令牌寿命的默认值两家不同、合计比例不是窗口、套餐徽章显示下划线代号

- Symptom: 新接 Qoder CN 时，在官方 CLI 的 bundle 里 grep 不到任何端点或文件名，像是「没有账号端点」；找到了登录代码，又只见一份 WASM 加密的凭据（`.auth/user`），像是「本机导入与切号做不了」；额度信封里的 `totalUsagePercentage` 看着像一条总窗口；免费版的套餐代号 `personal_standard` 会被界面的按词配色当成入门付费档；真实账号登录后，卡片右上角的套餐徽章显示成 `PERSONAL_PROFESSIONAL`。前四条是从源码与界面规则推出来的，最后一条在真机上出现了。
- Root cause: ① 官方 CLI（`@qodercn-ai/qoderclicn`）的 bundle 把字符串字面量按「base64 再与重复密钥 `4apbsbWNDRwP` 异或」混淆（`_$d("…")` 调用），明文 grep 必然落空。② 它有**两条**登录路径、两份存储：主运行时把登录写进 `~/.qoder-cn/.auth/user`（自带的 `qoder_auth_wasm` 加密），内置的「Qoder Sign-in」对话框却走 SDK 路径，写**明文**的 `~/.qoder-cn/qoder_oauth_creds.json`。只看到第一份就会得出「做不了」的错误结论。③ 令牌寿命上游不说时，官方 SDK 记 30 天，magpie 插件记 1 天；而本仓库的额度读取只在临近过期时刷新，没有「401 再刷新重试」，寿命记长了会把一次本可刷新的过期报成「需要重新登录」。④ 信封里的 `totalUsagePercentage` 把专属积分包也算了进去，而专属包只对特定模型或 agent 先耗、不参与依次消耗，它是派生值，不是一份额度。⑤ 用量信封里只有套餐代号 `userType`，档位名在另一个接口：官方 CLI 读 `GET /api/v2/user/plan` 的 `plan_tier_name`，显示在账号旁（没有时显示 `Free`）。只把免费版映射成 `Free`、其余代号原样透传，专业版就成了下划线代号。
- Fix: ① 先生成一份保持字节偏移 1:1 的解码副本（base64 解开再异或，解码后的字面量用空格补到原长），再按偏移回看原文。② 本机导入与切号落在明文那一份上，只读写 `accounts.cn`，条目按官方读取代码的校验合成（缺 `userId` / `userName` / 两把令牌的记录宁可拒绝，也不写一条官方会略过的半登录），加密的那份不碰。③ [`qoder_cn.rs`](../crates/ss-accounts/src/oauth/agents/qoder_cn.rs) 的 `DEFAULT_TOKEN_LIFETIME_SECS` 取短的 1 天，注释写明取舍。④ 解析只把四个积分池当窗口（[`qoder_cn_parse.rs`](../crates/ss-accounts/src/usage/fetch/qoder_cn_parse.rs)），合计比例不读。⑤ 套餐代号读作档位名：`personal_standard` → `Free`、`personal_professional`（含试用期 `_trial`）→ `Pro`（与官方套餐接口对同一账号给的 `plan_tier_name` 一致），表外的代号去掉 `personal_` 前缀后每段首字母大写；不为档位名另发请求。契约见 [usage/README.md](features/usage/README.md) 的 qoder-cn 行与 [accounts/README.md](features/accounts/README.md)。
- Files: `crates/ss-accounts/src/oauth/agents/{qoder_cn.rs,qoder_cn_tests.rs}`、`crates/ss-accounts/src/usage/fetch/{qoder_cn.rs,qoder_cn_parse.rs,qoder_cn_tests.rs,qoder_cn_parse_tests.rs}`、`crates/ss-accounts/src/switch/{qoder_cn.rs,qoder_cn_tests.rs,paths.rs}`、`crates/ss-accounts/src/{agents.rs,service.rs,test_support.rs}`、`crates/ss-accounts/tests/fixtures/qoder-cn/`、`docs/features/{usage,accounts}/README.md`。
- Self-check: `cargo test -p ss-accounts --locked -- qoder` 与 `cargo test -p ss-accounts --locked -- switch::paths::tests`。用例钉住：授权页的五个参数与 client id；轮询 404、429、5xx 与缺 `token` 都算未授权，其它 4xx 立即结束；刷新 400 / 401 是登录作废；寿命换算的优先级与缺省值；官方存储条目的校验（缺一项就不是登录）、版本不对的文件读写都拒绝；换账号清上一个账号的组织字段；非法数值的池与缺省值的分野；专属包的 key 不重复、到期的专属包不画；真实回答的原样结构（Pro，额度用尽）钉在 `usage_captured_exhausted.json` 上；套餐代号的读法（实测的两个、试用期、表外代号）。排查同类问题：在厂商的 CLI 里找不到端点，先确认 bundle 的字符串是不是混淆的；以为客户端的凭据只存在加密存储里，先把 bundle 里**所有**写凭据的路径数一遍再下结论；徽章上出现下划线代号，先找厂商客户端把它显示成什么（官方 CLI 常有单独的「套餐」接口），再决定是另发请求还是用代号表。
- 取证与没验证的（没有账号时的替代办法）：把官方 CLI 包与现役的 magpie 插件（`@magpie-community/opencode-qoder-auth`，未混淆）下到各自的临时目录只读，两者在授权页参数、轮询、刷新、额度端点与请求头、存储文件形状上逐条一致；冲突处以官方 CLI 为准（共享池的键名顺序、上限取 `cap` 再 `total`）。**2026-12-06 晚些时候用户在本机登录了真实账号（Pro）**：登录与额度读取走通，令牌带 30 天寿命（登录响应自己给的，缺省的 1 天没用上）；用库里那把设备令牌做只读探针，读到了套餐接口、用量信封、账号状态接口的真实回答，与官方解析器的读法一致（键名 camelCase、`expiresAt` 是毫秒、信封里没有档位名）。**没有验证的**：刷新（令牌 30 天后才到期）、切号写回（本机没装官方 CLI）、团队共享池与专属包（账号里没有）——这三样仍只有官方解析器的读法佐证，那几份 fixture 是按它合成的。无凭据只读探针证实了这些：授权页的参数组合在线（302 到登录页并带回调）；轮询假 nonce 回 404 `NotFound`；额度与 userinfo 不带令牌回 401 `TOKEN_INVALID`，假令牌回 401 `TOKEN_EXPIRE`；拿编造的 refresh token 刷新回 400 `DeviceRefreshTokenPrefixInvalid`（顺带说明刷新令牌以 `drt-` 开头）。**没有被端点证实的**：刷新响应体的字段（只有官方解析器佐证）；带有效令牌时 `Cosy-ClientType` 与 `User-Agent: Qoder` 是否影响回答（不带 `User-Agent: Qoder` 的读取已走通，所以没有覆盖用户代理）；官方 CLI 是否真的读我们写出的那一条（只有它的读取代码佐证）。首次真机验证切号请：切一次号后启动官方 CLI。

## 2026-12-06 - WorkBuddy 接入的四个坑：资源包接口有两套请求体、池与资源包不能按数字对、网关只拒空 UA、刷新会轮换 refresh token

- Symptom: 真机上 WorkBuddy 的额度读回来了（套餐「高级版」，几池的数字都对），「套餐基础积分」有时间，「套餐赠送积分」却只有光杆进度条；夹具测试全绿，改解析器的数字对法没有用。另一处：第一版注释把网关规则写成「只认 `User-Agent: WorkBuddy/<版本>`」，与实测不符。
- Root cause: ① 官方客户端对同一对资源包接口（`get-user-resource-paid-packages` / `-free-packages`）发**两套请求体**：「有效资源包」弹窗那款（`OnlyValidPeriod` + `IsDisplayTotalInfo`）与算「当前套餐」那款（付费包带 `NeedRenewInfo`，免费包带当天切片起止 `SlicePeriodStartTime` / `SlicePeriodEndTime`）。夹具是用后一款抓的，正式代码发的是前一款，两边的回答不是一回事（旧款下各容量字段怎样没有对照完）。② 旧解析按「总量与剩余都相等」在资源包里找对应的那一份，而官方客户端**不按数字对**：它按一张固定的「资源包代码 → 积分池」表分组（`app.asar` 里 `main/account.js` 的 `resolveCreditGroupPackageCodes`）。③ 网关拒的是**不带 `User-Agent`** 的请求（403、业务码 10085「请求不合法」）；带上真令牌实测，`SkillStar/x`、`WorkBuddy/5.5.6`、`WorkBuddy` 都放行。④ 刷新**会轮换 refresh token**，刷新后旧的作废；本机导入复制的是客户端那套会话，两边各自刷新会互相换掉对方手里那把（旧的是否**随即**作废没有验证）。
- Fix: ① 请求体换成官方「当前套餐」那两款（[`usage/fetch/workbuddy.rs`](../crates/ss-accounts/src/usage/fetch/workbuddy.rs) 的 `paid_body` / `free_body`），带官方的全部包代码，与夹具同源。② 池与时间的配法改成官方代码表（[`workbuddy_parse.rs`](../crates/ss-accounts/src/usage/fetch/workbuddy_parse.rs) 的 `group_codes`），套餐池另认汇总点名的 `SubscriptionPackageCode`。这一池的时间由哪一份还在本期里的资源包定（`the_pack`）：按期刷新的池（套餐、赠送）取本期最早结束的一份（官方的「下次刷新时间」，已用完的也算）；按份到期的池（购买积分、奖励）取**还有余额的**资源包里最早到期的一份（官方的「最近到期时间」）。第一版把「一池里好几份资源包」当成给不出统一窗口、只给光杆进度条，是错的：官方对奖励池照样给「最近到期时间」，而且只看还有余额的——同一时刻的官方截图里，一份次日到期但已用完的签到包没有算进去（2026-12-06 核对）。按份到期的两池（购买积分、奖励）记成到期型窗口（`expiring`），界面按到期日读牌；是不是到期型只看池的种类。资源包上的本期起止按**北京时间**读（`YYYY-MM-DD HH:MM:SS`；同一行的毫秒时间戳换成 UTC+8 与它对得上）。③ UA 仍按官方客户端自报（`WorkBuddy/5.12.3`），注释与文档改写成实测规则。④ 切号不写回、凭据保护的信封不解（[D-127](decisions.md#d-127workbuddy-的凭据保护信封不解密切号不写回账号走官方浏览器外链登录)）。
- Files: `crates/ss-accounts/src/oauth/agents/{workbuddy.rs,workbuddy_tests.rs}`、`crates/ss-accounts/src/switch/{workbuddy.rs,workbuddy_tests.rs,paths.rs}`、`crates/ss-accounts/src/usage/fetch/{workbuddy.rs,workbuddy_parse.rs,workbuddy_tests.rs}`、`crates/ss-accounts/src/{agents.rs,token_import.rs,token_import_tests.rs}`、`crates/ss-accounts/tests/fixtures/workbuddy/`、`docs/features/{usage,accounts}/README.md`。
- Self-check: `cargo test -p ss-accounts --locked -- workbuddy`。钉住：登录的 `state` → 换票 → 取账号三步与「还没好」的业务码（11217 / 12151）、登录超时与取消；信封的三态分（401 是凭据失效、429 与 5xx 是对端忙、403 与业务码非 0 是被拒）；刷新带 `X-Refresh-Token`；请求头里的 Bearer、`X-User-Id`、`X-Domain` 与 UA；三份请求体的原文；用真机夹具钉住的几池数字、池名与顺序，三池各自的时间（奖励池取还有余额的签到包里最早到期的那一份，已用完而更早到期的算不进去；按期刷新的池取本期最早结束的一份，已用完的也算；哪两池是到期型——没配上时间也照记）；官方代码表的自洽（接口表 21 个代码互不重叠，池表是它去掉 `free`）；北京时间与切片范围；登录文件的明文读取、信封报错、不写回；粘贴的裸 JWT 按 `sub` 认出账号。真机复核（2026-12-06，macOS，WorkBuddy 5.12.3）：浏览器外链登录、账号回答、access token 的 JWT `sub` 就是 uid、刷新轮换、刷新后额度照读、汇总几池的数字与池名、资源包两个接口的查询；对着本机开了凭据保护的真实登录文件，本机导入与粘贴导入都如实报错；用户当晚在应用里登录后（22:49），应用读回并存库的三池时间与官方客户端同一时刻的显示逐秒一致（套餐与赠送 12/16 13:21:18，奖励池 12/17 00:00:42）。**没验证的**：企业账号与国际版（`workbuddy-ai`）没有账号；旧 refresh token 是否随即作废；切号按钮的报错 2026-12-07 在界面上看到了：是一枚照常亮着的 `play`，点了先白跑一轮刷新再报错，已改成不出可点的切换（见上面同日的条目）。同类症状（夹具绿、真机上有一池没时间）的排查顺序：先对请求体——夹具是用哪款请求体抓的、正式代码发的是哪款；再看官方客户端是按什么把资源包归到池里的，不要自己按数字对。取证入口：官方客户端 `app.asar` 的 `main/account.js`（`getCurrentPlan` / `fetchUserResources` / `buildSlicePeriodRange` / `resolveResourceCapacity` / `resolveCreditGroupPackageCodes`），解包产物用 Python 扫。

## 2026-12-06 - 额度弹出窗「分享长截图」的三个坑：屏幕外的部分拍不到、分享面板会把弹出窗带走、等显示帧把流程挂死

- Symptom: 顶栏「分享长截图」拍出来的图只有滚动视口里那一截（后面几张卡被截断）；或者系统分享面板刚弹出就消失，弹出窗跟着一起收起；或者点了按钮转圈不止、弹出窗钉在分享态关不掉（编排测试则卡到 30 秒超时）。
- Root cause: ① 面板常态把卡片列表挂在限高 392pt 的 `<Scroll>` 里、整块再限高 `QUOTA_POPOVER_MAX_H`；窗口服务器合成的那条截图路（`CGWindowListCreateImageFromArray`）又只拍得到屏幕内的那一截，长面板展开后超出屏幕的部分直接没有。② `NSSharingServicePicker` 是锚在弹出窗上的另一个窗口，而弹出窗的失焦 / 外点 / `Escape` 收起（`residentWindow.ts` + `popover_dismiss.rs`）在分享面板一出现就会触发——锚它的窗口一收，分享面板跟着没。③ 等布局落地的 `settle()` 用 `requestAnimationFrame` 数显示帧，而显示帧只在有窗口在屏时才来：无头测试里没开窗口的测试文件永远等不到，真机上窗口不在屏时同理。
- Fix: ① 截图前先进截长模式（`capturing`：外层不设 `maxHeight`、列表换成不裁切的普通列，弹出窗靠 `sizeToContent` 撑到全高），再用 `cacheDisplayInRect:toBitmapImageRep:` 进程内渲染整块 `contentView`（[`gui/native/src/quota_shot.rs`](../gui/native/src/quota_shot.rs)）——2026-12-07 起截长模式不再挂在弹出窗上，改在一扇从不显示的后台截图窗里出图，接口随之改名 `captureShot()`，见上面同日的条目；代价是背景模糊这类 Core Animation 效果不在图里（面板挂在 `backdrop="none"` 的透明窗上，本来就没有）。② 截图与分享期间用 `trayPopoverPinned` 拦住全部自动收起，委托回报（选定服务 / 关掉）后才放行并收起；截图一拿到就先无条件复制到剪贴板（不依赖分享面板弹不弹得出来），委托 5 分钟没回报按「面板没弹出来」拒绝。③ `settle()` 最多等 3 帧、总时长封顶（`SETTLE_MAX_MS`），到点照常往下走，不让钉住的弹出窗挂在等待里。
- Files: `gui/native/src/quota_shot.rs`、`gui/native/src/facades/quota_shot.rs`、`gui/src/shell/quotaLongShot.ts`、`gui/src/shell/quotaLongShot.test.ts`、`gui/src/shell/residentWindow.ts`、`gui/src/pages/accounts/quotaPopover.tsx`、`docs/features/accounts/README.md`。
- Self-check: `nsh test gui/src/pages/accounts/quotaPopover.test.tsx`（`capture mode lays the whole card list out without a scroll box, then restores it` 锁截长模式不挂滚动盒且高度超过 `QUOTA_POPOVER_MAX_H`）；`nsh test gui/src/shell/quotaLongShot.test.ts`（原生截图、剪贴板与分享面板换成假实现：`the long shot lands on the clipboard first, then the share sheet opens` 锁「截图 → 剪贴板 → 分享面板」的顺序，其余几条锁两条出路的失败组合、平台不支持与重入）。真机复核（2026-12-06，macOS）：探针把面板挂进 `kind="popup"` 窗，`QuotaShot.capturePopover()` 拿到 680×1266 的 PNG（三张卡完整，圆角与透明度保留），`NSSharingServicePicker` 锚在分享按钮处弹出。没验证的：分享面板里服务列表的实际内容，以及「选定服务后委托回报 → 收起弹出窗」这一段（`nsh test --target macos` 的宿主里 Escape 关不掉系统分享面板）；Windows / Linux 尚无实现，`QuotaShot.supported()` 为 false 时直接提示暂不支持。

## 2026-12-06 - Antigravity 卡片只有「Claude and GPT models」两行、没有 Gemini 额度：Cloud Code 按 User-Agent 把请求当成旧客户端

- Symptom: 账号页的 Antigravity 卡只有 `Claude and GPT models · Weekly` / `· 5h` 两行，没有任何 Gemini 窗口；刷新是成功的（`usage.error` 为空、时间在走）。官方客户端同一时刻读到两组四个桶（`agy usage --json`：`Gemini Models` 的 `gemini-weekly` / `gemini-5h`，加 `Claude and GPT models` 的 `3p-weekly` / `3p-5h`）。夹具与解析测试全绿，改解析器没有用。
- Root cause: `retrieveUserQuotaSummary` 的**内容随请求头 User-Agent 变**。服务端先按 `antigravity/<客户端>/<版本>` 认客户端；版本旧或解析不出来、又没有较新的 `cl=`，就按旧客户端处理，响应里整个略掉 Gemini 组，只剩 `3p-*`。SkillStar 发的是 `antigravity/2.25.0 darwin/arm64`（两段式、没有 `cl`），两条都踩中。降级后的汇总仍非空，所以 `fetchAvailableModels` 兜底不触发，卡片看起来一切正常。2026-12-06 真机 A/B（同一个 access token、`daily-cloudcode-pa`、请求体 `{}`，只换 UA，19 个变体）：给全量的有 `antigravity/hub/2.24.0`（带不带括号）、`antigravity/acp/1.3.0 (…)`、`antigravity/cli/1.4.5`（带不带括号、带不带 `cl`）、`antigravity/hub/2.25.0 darwin/arm64`、`antigravity/hub/1.0.0 (…cl=1012564305)`、`antigravity/2.25.0 (…cl=1012564305)`；只给 `3p-*` 的有 SkillStar 的旧 UA、`antigravity/hub/1.0.0`、`antigravity/cli/1.0.0`；UA 为空是 403。`x-goog-api-client` 有无不影响结果，`loadCodeAssist` 的回答在两种 UA 下逐字节相同。
- Fix: [`usage/fetch/antigravity.rs`](../crates/ss-accounts/src/usage/fetch/antigravity.rs) 的 `user_agent()` 改成官方 CLI 的拼法 `antigravity/cli/1.5.25 (aidev_client; os_type=<os>; arch=<arch>; cl=1012564305)`，版本与 `cl` 同时给足（任一维度的阈值上调都不受影响）；请求头收敛成官方 Go 客户端实际设的三个（去掉旧 Node 客户端遗留的 `x-goog-api-client`）。解析器不动，只把桶名归一改成循环剥状态词：真机桶名是 `Weekly Limit Remaining`，旧实现只剥一层，落盘标签一直是 `… · Weekly Limit`，靠 UI 再压一次。契约见 [usage/README.md](features/usage/README.md)。
- Files: `crates/ss-accounts/src/usage/fetch/{antigravity.rs,antigravity_parse.rs,antigravity_tests.rs}`、`crates/ss-accounts/tests/fixtures/antigravity/quota_summary_two_groups.json`、`docs/features/usage/README.md`。
- Self-check: `cargo test -p ss-accounts --locked -- antigravity`（`the_user_agent_names_a_current_official_cli_build` 钉死 UA 原文与三个请求头，`a_captured_summary_keeps_the_gemini_group_ahead_of_the_third_party_one` 用真机原样夹具锁四个窗口与剥净的标签）。真机复核走 crate 内临时 `#[ignore]` 探针（`fetch_with_identity`，只读、不写账号库；`provider_state` 里把 `onboard_attempted` 置真，免得探针去建项），四个窗口齐全后删掉探针。同类症状（少了一整组、又不报错）的排查顺序：先 `agy usage --json` 看官方读到几组，再用同一个 token 只换 UA 打一次 `retrieveUserQuotaSummary`。服务端规则没有公开承诺，阈值可能再动：卡片又只剩 `3p-*` 时先抬 UA 的版本与 `cl`（版本看 `agy --version`，`cl` 看本机 `go version -m "$(command -v agy)"` 首行的 `cl/<数字>`；UA 构造函数从全局读 `cl`，来源没有追到底，服务端只看它够不够新）。取证入口：官方 proto 定义嵌在二进制里（`google/internal/cloud/code/v1internal/quota_summary.proto`，按 FileDescriptorProto 头 `0x0A <长度> <名字>.proto` 扫出来解码），响应是 `groups[].buckets[]`，每桶 `bucketId` / `displayName` / `window` / `remainingFraction` / `resetTime` / `disabled`。没验证的：顶层 `buckets` 与 `disabled` 桶的含义（本机样本里都没出现）、`auth_method=` 的取值（官方 CLI 的 UA 还带 `auth_method=consumer`，这里没有发）。

## 2026-12-06 - ZCode 额度卡一直「需要重新登录」：官方 4.x 换了凭据加密与业务令牌，SkillStar 三处都没跟上

- Symptom: 官方 ZCode 升到 4.x 之后，账号页的 ZCode 卡片额度读不出来（显示需要重新登录）；「从本机导入」报凭据不是 `enc:v1`，粘贴 `credentials.json` 里的值也导入不了；官方客户端自己一切正常。
- Root cause: 三处断点，缺一处卡都回不来。① 官方 4.x 把 `~/.zcode/v2/credentials.json` 改成 `enc:v2:{source}:{fingerprint}:{nonce}.{tag}.{ciphertext}`——主密钥是随机数，另存在系统钥匙串（service `ZCode Credential Encryption`，账号 = 文件绝对路径的 SHA-256）或托管密钥（`ZCODE_CREDENTIAL_SECRET`）里；SkillStar 只认 `enc:v1`，本机会话直接读不了。② 官方取 bigmodel 的业务令牌时，关联账号那条（`oauth:linked_bigmodel`，须 `userId` 等于本机 `user_info.id`）优先于登录腿的；登录腿那条早已被上游判过期（`登录状态已过期`），SkillStar 一直用的是它。③ 额度读取只有业务令牌一条授权通道，`getCustomerInfo` 一个 401 就把整次读取判成 `AuthRequired`——哪怕 JWT（`zcodejwttoken`，没有过期时间）还能读 `zcode.z.ai` 的资料与余额。还有第四处让它「修了也不自动好」：SkillStar 存的是自己那份令牌拷贝，ZCode 令牌又没有可走的刷新；已被标记的卡片不参与自动刷新（`gui/src/pages/accounts/autoRefresh.ts` 的 `isEligibleForAutoRefresh`），只修读取层，旧卡片仍然是红的。
- Fix: ① `switch/zcode_store.rs` 读两代格式：v2 的密钥只读系统钥匙串 / 托管密钥，按 credentials.json 的文件戳在进程内缓存（读不到也缓存，账号列表刷新不反复起子进程）；写入跟随存储当前方案，密钥读不到就写官方 4.x 仍认的 v1。② `switch/zcode.rs` 与粘贴导入按官方口径取关联账号的业务令牌，切号时清掉上一个会话的关联条目。③ `usage/fetch/zcode.rs` 分 JWT / 业务两条通道：至少一条读回身份即成功，两条都没读回才报 `AuthRequired`；有数字、只是配额上限被拒时成功并在 `snapshot.error` 里说明。④ `service.rs` 在读取被拒（整次，或只读回一半）后读官方客户端的会话：同一个账号且另有一套令牌，就拿它再读一次，读得回来才落库（`reread_with_the_clients_zcode_session`，先例是 Cursor 的 `heal_cursor_tokens_from_local`）。
- Files: `crates/ss-accounts/src/switch/{zcode_store.rs,zcode_store_tests.rs,zcode.rs,zcode_tests.rs,antigravity_wincred.rs}`、`crates/ss-accounts/src/token_import.rs`、`crates/ss-accounts/src/usage/fetch/zcode.rs`、`crates/ss-accounts/src/service.rs`、`crates/ss-accounts/src/service_zcode_tests.rs`、`crates/ss-accounts/src/test_support.rs`。
- Self-check: `cargo test -p ss-accounts --locked -- zcode`（两代格式的已知答案、关联令牌、双通道合成、自愈）。测试里派生密钥的用例必须占着 `test_support::Sandbox`：v1 候选密钥里有环境变量来的那把，不占环境锁的用例会被并行用例中途换掉密钥（本轮就撞上一次「写入后回读解密失败」）。系统密钥的缓存按 credentials.json 的路径走：同一路径换一把假密钥的用例要先改文件戳，否则命中的还是上一次的缓存。真机复核（2026-12-06，macOS + 官方 4.1.2）：`switch::zcode::read` 解开本机 `enc:v2:os` 的会话并取到关联令牌，`usage::fetch::zcode::fetch` 返回 `quota/limit` 的 5h / 周两个窗口、档位 `max`。取证口径：官方包 `app.asar` 里的 `tokenSetFromSnapshot` / `materialFromSnapshot` 决定令牌怎么取，改口径前先回查这两段；反编译产物用 Python `re.finditer` 扫（ugrep 的上下文正则会炸）。同类「官方升级后导入失效」先看凭据前缀是不是换了版本，再看 `security find-generic-password -s "ZCode Credential Encryption" -a <sha256(绝对路径)>` 在不在。没验证的：Windows / Linux 的条目命名（按官方自带的 keyring 库约定实现）、`zai_cn` 登录腿、Linux 上官方用的是 Secret Service 还是内核 keyutils。

## 2026-12-06 - 网格/列表切换卡顿：两条视图各自打包，整块卡板销毁重建

- Symptom: 真实窗口里点工具栏的网格/列表切换（我的技能 / 市场 / 卡组的同一枚 `BarViewToggle`）明显卡顿，切换的第一帧掉帧；技能越多越明显，切回网格比切到列表更重。
- Root cause: 卡板 `<List>` 的行数据按视图各自打包——网格按网格列数、列表按 1 列。切视图把行数与每行槽数一起换掉（56 个技能：网格 21 行 × 3 槽 vs 列表 56 行 × 1 槽），`keyExtractor` 的行键与 `<Each key="index">` 的卡槽键全部变化，整块卡板被销毁重建。headless `nsh test --trace` 实测单次切换 5603 个 mount op / 4744 个 mount item：创建 600 个 View、207 个头像 `Image`、78 段 `Text`，提交 10.3–17.4 ms（引擎侧建树与前 13 行的测量），这笔提交正好压在分段滑块 200ms 的滑行上。
- Fix: 卡板行永远按网格列数打包，列表模式把同一行的卡在这行里竖排、每槽铺满内容宽（`chrome/cardShell.ts` 的 `cardBoardColumns` / `cardBoardTrackWidth` / `cardBoardRowStride` / `cardBoardRowStyle`，三个卡板共同使用）。切视图只改 `flexDirection`、行高与卡宽，行键与卡槽键不变，卡节点原地复用。列表模式一行 = 网格一行（默认窗宽三卡竖排），视口窗口按行计，因此列表模式的挂载量与网格模式相同（卡间与行底都用 `listGap`，行高 = 列数 × (卡高 + 间距)；尾行短也留整行高，`<List>` 的均匀行高成立）。
- Files: `gui/src/chrome/cardShell.tsx`、`gui/src/pages/my_skills/canvas.tsx`、`gui/src/pages/marketplace/board.tsx`、`gui/src/pages/skill_cards/index.tsx`、`gui/src/chrome/virtualGrid.test.tsx`、`gui/src/pages/my_skills/mySkills.test.tsx`、`docs/features/frontend/README.md`、`docs/features/skills/README.md`。
- Self-check: `cd gui && nsh test --trace <某个会点切换的测试文件>`，读 `press(id:my-skills-view-list)` / `press(id:mk-view-list)` 的批。修复后：我的技能 217 / 210 个 mount item、`Create` 为 0、提交 0.55–1.45 ms；市场 247 / 240 个、提交 0.5–0.7 ms（修复前我的技能同一步是 1376 / 4744 个 mount item、成百的 `Create` 与 `Delete`，提交 10.3–17.4 ms）。`virtualGrid.test.tsx` 的「card boards pack rows by grid columns in both views」锁打包与行高，`mySkills.test.tsx` 的「the view switch restyles the same rows」锁住列表模式下第 4 张卡仍落在行 1（即行槽没换）。拿真实窗口复核：`nsh run gui --target macos --fps -v` 点切换，`drain` 应留在个位数毫秒。

## 2026-12-04 - 页面切换每切一次掉帧：保活页容器的 `zIndex` 切换

- Symptom: 真实窗口（95 Hz 显示，`nsh run gui --target macos --fps -v`）里每次切页都在动画起点掉 2–4 帧：`drain` 均值 23.0 ms（最坏 57.6 ms）、`frame` p95 7.15 ms（最坏 58.1 ms）、4.2% 的帧超过一个刷新周期；设置 / 项目这类轻页也一样。
- Root cause: `Shell.tsx` 的八个保活页容器各自写 `zIndex: active() ? 1 : 0`。`nsh-core` 的 `zIndex` 是布局键（`style.rs`：`ZIndex = "zIndex": Layout "number"`），同时决定原生堆叠顺序：每次切页都改两个页容器的 zIndex，等于让同一个 commit 重排两个数千节点的子树并让平台侧重排原生视图，这笔主线程 apply 就压在动画第一帧上。
- Fix: 页容器不再写 `zIndex`，只保留 `opacity` / `pointerEvents` / `crossfadeTransition()`。页面按 DOM 顺序叠放，交叉淡入淡出的两个 alpha 和为 1，混合结果与之前一致，切页的 commit 只剩 opacity 与命中测试的变化。
- Files: `gui/src/shell/Shell.tsx`、`gui/src/shell/Sidebar.tsx`、`gui/src/pages/mcp/index.tsx`、`docs/features/frontend/README.md`。
- Self-check: 同一段 700 ms 自动切页探针，同一进程热重载前后各测 25 s（95 Hz）：`drain` 均值 23.0 → 1.8 ms（最坏 57.6 → 4.6 ms）、`frame` p95 7.15 → 3.09 ms（最坏 58.1 → 7.1 ms）、超过一个刷新周期的帧 4.2% → 0.0%。日常核对：`nsh run gui --target macos --fps -v`，切页时 `tick` 保持 < 2 ms、`drain` 留在个位数毫秒。`Sidebar` 双模式轨道与 `McpScopePane` 是同一写法，也一并改成 DOM 叠放；它们没有单独做前后对比。`McpScopePane` 的切换目前主要由面板内容重挂载构成（每次切 212–532 个 mount item、点开时 `drain` 8–23 ms），要再快得让三个面板保活常驻，那一项还没做。`SliderSegmented` 的 `zIndex` 是常量（0 / 1），不参与切换。

## 2026-12-02 - 自定义 Cargo 构建目录时 GUI 打包自锁

GUI 包过期时，外层 Cargo 持有构建目录锁并等待 `gui/host/build.rs`，而 `nsh build` 启动的内层 Cargo 继承 `CARGO_TARGET_DIR` 后等待同一把锁。宿主把内层 Cargo 的产物和中间文件放在自己的 `OUT_DIR/nsh`，同一构建配置可以复用缓存。验证时设置独立的 `CARGO_TARGET_DIR` 并触发一次 GUI 包重建，检查生成的 `bundle.js` 非空。

## 2026-12-01 - Windows 调试版 skillstar 启动即栈溢出，以及空库下发布者页测试竞态

- Symptom: Windows CI 上 `ss-bin --test cli_startup` 全部 3 条用例在子进程主线程崩溃（`thread 'main' has overflowed its stack`）；macOS CI 空 `$HOME` 上 `publisher.test.tsx` 的「两级返回」用例在点开仓库行后等待 20 秒超时（屏幕已绘出 21 张技能卡），且并发跑真实库读写时可能出现 `error database is locked`。
- Root cause:
  1. **Windows 默认主线程栈 1 MiB 不够**：调试版 `skillstar` 调用 Clap derive 生成的 `<Commands as Subcommand>::augment_subcommands`（约 376 KiB）及子命令 `<ChannelCommand as Subcommand>::augment_subcommands`（约 634 KiB），单条调用链（约 1,010+ KiB）叠加上层栈帧即超过 Windows 默认 1 MiB 栈上限；`cargo test -p ss-app` 的测试线程由 libtest 分配 2 MiB 栈而掩盖了该问题。
  2. **UI 测试直接驱动真实 `App.tsx` + 空库竞态**：旧版 `publisher.test.tsx` 通过 `MarketplacePublisher` 读写真实 `$HOME/.skillstar/marketplace.db` 并触发线上 `skills.sh` 同步；首次预读抓到 `firstRepoSkill = null`，随后点开仓库行时后台补种才刚写完技能卡片，既会引发 `database is locked`，又因仅匹配 `firstRepoSkill` 或 `pd-empty` 而超时。
- Fix:
  1. **永久瘦身 Clap debug 栈帧并加 1 MiB 栈回归门禁**：将 `ChannelCommand` 通过 `#[command(flatten)]` 拆成 `ChannelAdminCommand`（15 项）与 `ChannelSubscriptionCommand`（8 项），将 `McpCliCommand` / `McpBackupsCommand` 迁入独立模块 `crates/ss-app/src/cli/mcp_args.rs`，并将多参数子命令抽取为 `#[derive(Args)]` 结构体，把调试版最长 `augment_subcommands` 调用链总栈帧压降至约 475 KiB（最大单函数约 210.4 KiB）；同时在 `crates/ss-app/src/cli/mod.rs` 新增 1 MiB 线程栈回归测试 `cli_command_tree_fits_within_windows_1mib_stack`，并保留根 `build.rs` 为 Windows 保留 8 MiB 栈（MSVC `/STACK:8388608`，GNU `-Wl,--stack,8388608`）作纵深防御、在 `tests/cli_startup.rs` 打印可读 stderr。
  2. **离线隔离发布者页 UI 测试**：从 `gui/src/pages/marketplace/publisher/index.tsx` 导出可注入的 `PublisherBody`，新建离线内存装置 `publisher.test.host.tsx`（使用 `acme.test` 内存夹具跳过头像拉取与 SQLite 读写，含 `stale -> syncer -> fresh` 延迟补种场景），改写 `publisher.test.tsx` 的 UI 测试直接驱动 `./publisher.test.host.tsx`（含补种转换回归断言，不再静默跳过）。
- Files: `crates/ss-app/src/cli/mod.rs`、`crates/ss-app/src/cli/mcp_args.rs`、`crates/ss-app/src/cli/mcp_hub.rs`、`crates/ss-app/src/cli/channel/`、`build.rs`、`tests/cli_startup.rs`、`gui/src/pages/marketplace/publisher/index.tsx`、`gui/src/pages/marketplace/publisher/publisher.test.host.tsx`、`gui/src/pages/marketplace/publisher/publisher.test.tsx`。
- Self-check: `cargo test -p ss-app --locked cli_command_tree_fits_within_windows_1mib_stack`、`cargo test -p ss-bin --test cli_startup --locked`、`COLD_HOME="$(mktemp -d)" && CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup" HOME="$COLD_HOME" nsh test gui/src/pages/marketplace/publisher/publisher.test.tsx`（确认 `$COLD_HOME` 不产生 `.skillstar/marketplace.db`）。

## 2026-11-27 - 左侧菜单收缩/展开卡顿掉帧：`ViewRef.animateLayout` 传染主面板整棵子树与隐藏保活层重复重排

- Symptom: 点击左侧栏折叠/展开按钮（`sidebar-collapse`）时肉眼明显卡顿掉帧；macOS 120Hz 实测仅单页挂载时点击批 `drain` 达 `30–44ms`、动画帧 `tick` 达 `8–12ms`（`59%–95%` 帧超时），访问过市场/卡组/MCP/设置等 5 个保活页后更恶化至 `drain 73–77ms`、`tick 22–31ms/帧`。
- Root cause:
  1. **`Shell.tsx` 对 `railLaneRef` / `mainPanelRef` 调用 `glideLayout`（`ViewRef.animateLayout`）**：在 `nsh-core`（`layout_scope.rs`）中，`ViewRef.animateLayout` 不仅覆盖目标节点的整棵子树，还会沿共同祖先（`Shell` 根视图）把同一 commit 中发生尺寸变化的兄弟容器（`mainPanel`）及其全部重排子孙拉入 `MountItem::LayoutAnimation`。macOS 平台对批内每个动画视图在首帧执行两遍 `view.moved()`（先置新 frame 再复原旧 frame，400–2000 个视图即 800–4000 次 `NSView.setFrame` + `decor::apply`），随后在 200ms 内的每一刷新帧逐一执行 `setFrame`、`decor::apply`（圆角/边框/裁剪图层重塑）与 `resize_content_layers` / `revisit`（截断文本与 Canvas 重光栅化），并触发 `surface.defers_batches()`。
  2. **隐藏保活容器用 `left: 0; right: 0` 贴边导致全量 Taffy 重排**：`Shell.tsx` 的 8 个保活页、`my_skills/canvas.tsx` 的 `ScopePane`、`mcp/index.tsx` 的 `McpScopePane` 以及 `Sidebar.tsx` 的双模式轨道用 `opacity: 0` 保活且以 `right: 0` 铺满父宽；虽然 `createPaneWidth` 冻住了隐藏页的 `paneWidth`，但主面板或侧栏改宽时所有已挂载的不可见页面、隐藏的 `ChannelsScope`、隐藏的 `AccountsProviderMenu`（含 8 枚 `<AgentIcon>` SVG 重新解码）仍全部参与 Taffy 重排与文本测量。
  3. **折叠时节点销毁重建、文本清空重排与主菜单抢帧**：`SidebarGitHubEntry` 用 `<If when={!props.collapsed}>` 在折叠时反复 `Remove/Delete` 与 `Create/Insert` 节点；`ModeSwitcher` 把 `label` 改为 `""` 触发额外 `MountItem::Text`；`desktopShell.ts` 的 `Menu.setApplicationMenu` 仅延迟 `0ms`，在点击紧邻帧重建整个 macOS `NSApp.mainMenu`。
- Fix:
  - `gui/src/shell/Shell.tsx`：移除侧栏折叠时的 `glideLayout([railLaneRef, mainPanelRef])`，单帧同步落位；每个保活页容器改用按 `active()` 门控的像素宽 `pageW`（来自 `shellPanelInnerWidth()`），隐藏页冻结上次宽度，Taffy 命中缓存零重排，切回时同步追平。
  - `gui/src/shell/Sidebar.tsx`、`skillsNav.tsx`、`SidebarGitHubEntry.tsx`、`chrome/segmented.tsx`：对 `SkillsNav` 与 `AccountsProviderMenu` 的折叠态与容器宽按 `railMode()` 各自门控冻结；`SidebarGitHubEntry` 改用 `display: "none"` 保活消除折叠节点增减；`SliderSegmented` 新增 `hideLabels` 纯样式隐藏标签，不再清空文本内容。
  - `gui/src/pages/my_skills/canvas.tsx`、`gui/src/pages/mcp/index.tsx`：`ScopePane` / `McpScopePane` 在隐藏态冻结像素宽（仅在 `shellPanelInnerWidth() > 0` 时启用，保留无壳单测的 `100%` 弹性回退），并惰性挂载 `ChannelsScope`。
  - `gui/src/shell/desktopShell.ts`：后续 `Menu.setApplicationMenu` 合并防抖延至 `180ms` 并在卸载时清理定时器。
- Files: `gui/src/shell/{Shell,Sidebar,skillsNav,SidebarGitHubEntry}.tsx`、`gui/src/shell/desktopShell.ts`、`gui/src/chrome/segmented.tsx`、`gui/src/pages/my_skills/canvas.tsx`、`gui/src/pages/mcp/index.tsx`、`gui/App.test.tsx`、`docs/features/frontend/README.md`。
- Self-check: 跑 `nsh test --trace --filter "collapsing the sidebar preserves" gui/App.test.tsx` 确认 `press(sidebar-collapse)` 批内零 `LayoutAnimation`、零 `Create/Insert/Remove/Delete`，且多页挂载后 `Frame` 数与单页一致；用 `nsh test --target macos --fps -v gui/App.tsx` 实测 5 页挂载下 `tick` 保持 `< 2ms`。禁止在 `Shell` 侧栏或主面板容器上挂 `ViewRef.animateLayout`，也不要把 `opacity: 0` 保活容器写成随父宽拉扯的 `left: 0; right: 0`。

## 2026-11-25 - DeepSeek Harness 的「移出原配置」提示成功，条目却还在

- Symptom: MCP 页「未纳管 MCP」里对 DeepSeek Harness 的条目点「移出原配置」，弹出「已按账本安全移除」，条目原地不动。同一次操作落到同一 Agent 的四个 profile 文件上结果不同：`headless` / `web` 里的被删了，`desktop` 里的一个字节没动。同一批条目点「无损纳管」也不报错，但 DSH 里变成同一个 `serverName` 注册两次（日志 `registry conflict … rolled back`，多起一份 stdio 进程）。未纳管行里的远程服务显示成 `STDIO`。
- Root cause: 三处都出在 DSH 适配器对「哪几行算这个条目」的认识，不在调用方。
  1. `remove_unmanaged_server` 复用了账本撤回的删除器，而 DSH 分支的 `is_owned_dsh_insert` 只看每个 `- insert:` 块的**首行**有没有 `# skillstar` / `# magpie`。magpie 把标记放在块内第二行（`- insert:` / `    # magpie` / `    - id: …`），首行没有，于是被判成「不是自己的，不许动」。判完返回原文，`write_lossless_with_backup` 比对字节相同跳过写入，一路 `Ok` 回到界面。旧布局（`- insert: # magpie`）能命中，所以不同文件结果不同。
  2. 同一个判定在写路径上。纳管 = 把发现的定义记进账本再同步，同步先删「自己拥有的同名行」再追加 `- insert: # skillstar` 块；标记在第二行的原行删不掉，原行与新块并存。
  3. `dsh_extract_servers` 只把 `http` / `sse` 认成远程，其余一律 `Stdio`；写入侧发的是 `transport: http`。DSH 自带的 `@deepseek-ai/dsh-mcp-client` schema 是 `z.union([z.const("stdio"), z.const("streamable-http")])`，远程只有 `streamable-http` 一个合法值。读和写各错一半。
  4. 界面与 CLI 的成功提示只看桥调用有没有抛错，不看这条还在不在 `foundServers`。
  5. 修掉前四条后条目仍可能换个层活着：DSH 把 `$DSH_HOME/cordis.patch.yml`（家目录层）叠在每个 profile 自己的 patch 之上，而 DSH 目标只列了 `config.yaml` 与 `profiles/*/cordis.patch.yml`。同名行在家目录层还有一条时，profile 里那条删了，DSH 照旧加载。同源的更大问题——往 DSH 不读的 `config.yaml` 写、纳管不接管别的工具写的行——在 [D-123](./decisions.md#d-123dsh-目标对齐-deepseek-harness-的-patch-分层纳管按服务名接管) 里处理。
- Fix: DSH patch 编辑器独立成 `edit/dsh_patch.rs`，按「顶层条目 → `insert` 行」的行跨度定位；标记在条目自身行内任意位置都算，删除精确到行，条目间的空行与顶格注释留在原处；落盘前重新解析并与预期语义树比对。删除入口带上 `RemovalScope`：`LedgerOwned` 只回收 SkillStar 自己的 `# skillstar` 行，`ByName` 按服务名匹配、不看是谁写的。`remove_unmanaged_server` 对目标的每个文件逐个执行，单个文件失败不中断其余文件；执行后回读，编辑器拒绝记 `remove_failed`（带原因），没有任何拒绝却仍残留记 `remove_found_incomplete`。`streamable-http` 读成 `Http`，远程写入改为 `transport: streamable-http`。GUI 与 CLI 以条目是否还在决定报成功还是失败。
- Files: `crates/ss-mcp-hub/src/edit/{dsh_patch.rs,dsh_patch_tests.rs,dsh_row.rs,yaml_lossless.rs}`、`crates/ss-mcp-hub/src/{model.rs,formats/mod.rs,formats/toml_yaml_formats.rs,library/discover.rs,library/sync.rs}`、`crates/ss-mcp-hub/tests/dsh_layers.rs`、`crates/ss-app/src/cli/mcp_hub_extra.rs`、`gui/src/pages/mcp/{state.ts,mcpStrings.ts,mcp.test.tsx,mcp.test.host.tsx}`。
- Self-check: `cargo test -p ss-mcp-hub --locked`——编辑器侧 `dsh_remove_by_name_ignores_where_the_marker_sits`、`dsh_withdrawal_takes_back_only_what_skillstar_wrote`、`dsh_remove_keeps_sibling_rows_and_inter_item_comments`、`dsh_upsert_leaves_one_row_of_the_name_whatever_wrote_the_others`、`dsh_upsert_keeps_the_id_and_what_it_does_not_model`、`dsh_transport_round_trips_streamable_http`、`dsh_edit_refuses_what_it_cannot_address_line_wise`；分层侧（`tests/dsh_layers.rs`）`remove_found_clears_dsh_rows_from_every_layer_whatever_wrote_them`、`adopting_a_dsh_row_leaves_one_row_of_the_name_in_the_home_layer`、`remove_found_reports_an_entry_it_could_not_remove`。再动 `RemovalScope` 或行匹配时记住：发现（`dsh_extract_servers`）与 `ByName` 删除必须用同一个键，否则「列得出来、删不掉」会换个形式复发。

## 2026-11-25 - 只在 macOS 上跑过的测试在 Windows 上的八种挂法

- Symptom: Windows CI 第一次跑到 `cargo test --workspace`：38 条失败，集中在 `ss-accounts`、`ss-channels`、`ss-skills`、`ss-mcp-hub` 的测试里；macOS / Linux 上同一棵树全绿。修完第一轮还剩 5 条：第 1 种的漏网之鱼，以及下面第 7、8 种。
- Root cause 与 Fix:
  1. **路径按字符串断言**：`s.ends_with(".codex/auth.json")`、`join("home/.grok/auth.json").display().to_string()`。Windows 的分隔符是 `\`。改用 `Path::ends_with` 与 `PathBuf` 相等——按分量比较，`/` 在 Windows 上同样是分隔符。
  2. **手拼 JSON 塞路径**：`format!(r#"{{"dataBaseDir":"{}"}}"#, base.display())`。Windows 路径里的反斜杠是非法的 JSON 转义，配置解析失败后回落到默认值。改用 `serde_json::json!` / `to_string`。
  3. **`File::open` 之后 `set_times` 倒填时间**：`File::open` 不带 `FILE_FLAG_BACKUP_SEMANTICS`，在 Windows 上打不开目录；只读句柄也没有 `FILE_WRITE_ATTRIBUTES`，对普通文件同样被拒。统一走 `test_sandbox::backdate`（Windows 上用 `OpenOptionsExt` 显式申请这两样）；只对文件时 `File::options().write(true)` 也行。
  4. **给 macOS 写的捷径没有平台条件**：`projects/binding.rs` 的 `symlink_pair` 借 `/tmp → /private/tmp` 造一对别名。Windows 上 `canonicalize("/tmp")` 读到的是当前盘上的 `\tmp`，捷径返回不带盘符的 `/tmp/…`，按 Rust 的定义不是绝对路径，被产品正确地拒绝。捷径现在只在 `Path::new("/tmp").is_absolute()` 时生效，Windows 走原本就备好的 junction 分支。
  5. **沙箱靠 `HOME` 重定向，被测代码却问操作系统**：`dirs::download_dir()` / `dirs::home_dir()` 在 Windows 上走「已知文件夹」接口，不看环境变量，用例把导出文件写进了 runner 的真实用户目录（用例自己的护栏拦下了）。把「导出到指定目录」从 `export_deck_bundle` 里拆出来（`export_deck_bundle_to`、`default_export_dir`），测试指定沙箱目录。
  6. **非 unix 的降级分支抽掉了用例的前提**：符号链接用例在 Windows 上退化成写一个普通文件，后面的断言却仍按链接写。只属于 unix 的性质用 `#[cfg(unix)]` 限定，平台无关的部分（BOM / CRLF 保留）单独一条在所有平台跑。
  7. **对 JSON 文本做路径包含判断**：`stored.contains(alias.to_str())`。清单是 JSON，Windows 路径里的 `\` 被转义成 `\\`。先用 `serde_json::to_string` 得到同样的转义形式再判断。
  8. **同一个夹具的三份拷贝各缺一半**：`ss-channels/subscription_installer_tests.rs` 里，一份钉了换行却手拼 `file://{规范路径}`（Windows 的规范路径带 `\\?\`，拼出来是废地址），另外两份用了 `local_file_url` 却没钉换行，克隆时 LF 被改写成 CRLF，内容哈希与清单不符。这正是 `windows-ci.yml` 教训 #5、#8 说过的事。三份合成一个 `stage_release_origin`，两件事一起做。
- Files: `crates/ss-accounts/src/{reconcile_tests.rs,service_tests.rs,switch/{codex,grok,kiro,zcode}_tests.rs,switch/paths.rs}`、`crates/ss-channels/src/subscription_installer{,_tests}.rs`、`crates/ss-mcp-hub/tests/lossless_sync.rs`、`crates/ss-skills/src/{test_sandbox.rs,health/tests.rs,materialize_tests.rs,projects/binding.rs,skill_bundle/mod.rs}`。
- Self-check: 本机复现不了（Docker 虚拟机只有 2 核，跑不动完整测试腿），只有 CI 的 Windows 腿能验证，所以推送前按这六条自查新写的测试；`cargo test --workspace --locked --no-fail-fast` 让一轮 CI 把失败报全。

## 2026-12-01 — CLI 首次升级遗留待重装记录

旧 CLI 在布局迁移前先写入清理完成标记，v1 安装锁随后才进入旧 hub。第二次清理看见标记就返回，用户的旧技能没有进入待重装列表。GUI 与 CLI 现在共用启动顺序。恢复时先合并可读的安装记录，完成清理后再删除旧锁。真实启动、旧标记和失败重试的自检见 [CLI 启动测试](../tests/cli_startup.rs)。

## 2026-11-25 - Windows 上导入普通本地文件夹、粘贴带盘符路径的命令、以 `file:///C:/…` 为来源都失败

- Symptom: Windows 上扫描一个不含 `.git` 的本地文件夹，报 `Failed to clone 'file:///C:/…' … does not appear to be a git repository`；粘贴 `npx skills add "C:\Users\me\repo" --skill x` 报「仓库格式无效」。此外凡是以 `local_file_url(临时目录)` 当来源的用例（技能更新、频道安装，20 余条）报 `Invalid source: Local path does not exist`。macOS / Linux 上同一操作正常。
- Root cause: 两处都只对 POSIX 路径成立。
  1. `ss_git::ops::local_file_url` 把盘符路径写成 `file:///C:/…`（三个斜杠；少一个 git 会把 `C:` 当主机名）。读回这个 URL 的地方却按 `C:/…` 开头判盘符，于是得到 `/C:/…`——带前导斜杠的路径在 Windows 上不是绝对路径。这样的读法有两份：`ss_skills::fetch::local_source_dir` 得到 `is_dir() == false`，`fetch_source` 跳过「就地借用本地目录」去 `git clone` 一个普通文件夹；`source_resolver::parse_local_source` 则直接报路径不存在。第一轮只修了前一处，21 条用例在第二轮才暴露后一处。
  2. `source_resolver::tokenize_shell_words` 在双引号内把任何反斜杠都当转义符吃掉（POSIX 里双引号内只在 `"`、`\`、`` ` ``、`$` 前才是；PowerShell 与 cmd 里根本不是转义符），`"C:\Users\me\repo"` 变成 `C:Usersmerepo`：含 `:` 又不是绝对路径，落到 `parse_github_shorthand` 报格式无效。不加引号的 `C:\Users\me\repo` 同理。
- Fix: `file://` URL 到路径输入的还原收拢成 `source_resolver::file_url_to_path_input` 一个函数，`local_source_dir` 与 `parse_local_source` 共用，在 Windows 上去掉盘符前那个属于 URL 的斜杠；分词器在双引号内按 POSIX 规则只在四个字符前当转义，不加引号的词一旦以盘符（`C:`）开头就整词保留反斜杠。
- Files: `crates/ss-skills/src/fetch.rs`、`crates/ss-skills/src/source_resolver.rs`、`crates/ss-skills/src/source_resolver_tests.rs`。
- Self-check: `cargo test -p ss-skills --locked`——`parse_install_input_keeps_windows_path_backslashes` 与 `file_url_path_input_keeps_the_caller_prefixing_rule` 三条腿都跑；`drive_letter_file_url_resolves_to_its_directory`、`source_parse_accepts_a_drive_letter_file_url` 与 `local_file_url_borrows_in_place` 在 Windows 腿守住。再写消费 `local_file_url` 产出的代码时走 `file_url_to_path_input`，不要另写一份还原逻辑。

## 2026-11-24 - 开发机上 `nsh test gui` 全绿，空的 `$HOME`（CI）上挂四条：装载尾的后台更新检查把夹具冲掉

- Symptom: 真实 `$HOME` 下 652/653，换成空的 `$HOME` 跑同一棵树挂 4 条：`App.test.tsx` 的侧栏折叠用例等 `id:skills-scroll` 超时；`mySkills.test.tsx` 的 `channel mutations …` 断言 `calls` 为 1 实得 2；`originMenu.test.tsx` 两条等 `skills:12` 超时，画面停在 `skills:0`。CI 的 runner 正是空库。
- Root cause:
  1. 空库的技能页走 `EmptyInstalled`，没有 `skills-scroll`（它只在 `CardPane` 里）。
  2. `state.ts` 的 `refresh()` 在 `loading.set(false)` 之后才调 `maybeCheckUpdates()`，读到的已经是刚播种的 hub 夹具。开发机的首装真实装载带 hub 技能，立刻起一次后台检查，`lastUpdateCheckAt` 落定、三十分钟节流窗口打开；空库机从没检查过，于是后台检查放行，`checkUpdates` 的 `finally` 再 `refresh()` 一次——计数用例多数一次，host 夹具被真实快照（空）冲掉。开发机上这次真实检查要走网络，冲掉的时刻晚于用例结束，所以一直没暴露。
- Fix: 按 `detailDrawer.test.host.tsx` 文件头的既有约定隔离：`originMenu` host 置 `busy` hold 挡住后台检查，并用 `setSnapshotLoaderForTest` 让后续 refresh 回到当前名单；计数用例在用例期间置 `busy`；侧栏折叠用例的等待锚点改为 `id:skills-scroll` 或空态的 `id:my-skills-goto-marketplace`。
- Files: `gui/App.test.tsx`、`gui/src/pages/my_skills/{mySkills.test.tsx,originMenu.test.host.tsx}`。
- Self-check: `CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup" HOME="$(mktemp -d)" nsh test gui`（真实的 `CARGO_HOME` / `RUSTUP_HOME` 要在覆盖 `HOME` 之前展开）。不要用 `SKILLSTAR_DATA_DIR` / `SKILLSTAR_HUB_DIR` 模拟：原生测试的 `IsolatedDataDir` 不中和 `SKILLSTAR_HUB_DIR`，真实 `~/.agents/skills` 也挡不住，会得出假失败。新写依赖 `skills` / `loading` 的测试 host，先对照 `detailDrawer.test.host.tsx` 的两道隔离。

## 2026-11-24 - 改了桥的签名，`nsh check gui` 仍按旧声明报 `Expected N arguments`，`nsh test` 的界面用例跑的是旧桥

- Symptom: 改 `gui/native` 的导出签名后，`nsh check gui` 在调用点报参数个数不对，重跑 `nsh check` / `nsh build` / `nsh test` 都不消失；`gui/.nsh/types/skillstar-gui/native.d.ts` 和 `gui/.nsh/rust/description.json` 的修改时间停在旧日期。界面用例对桥的改动没有反应。
- Root cause: nsh 每次带着 `CARGO_TARGET_DIR=<app>/target` 构建 describe 程序和测试运行器，构建完只要 `gui/target/debug/nsh-app-ss-gui-bridge-{describe,test,macos-host}` 存在就直接拿来用。huacnlee/cargo fork 忽略 `CARGO_TARGET_DIR`，产物落在 `gui/.nsh/rust/target`；`gui/target` 里留着fork 接管之前构建的旧程序，nsh 给旧 describe 程序盖的缓存戳一直不变，声明就被判定为最新。
- Fix: 把 `gui/target/debug` 下三个旧程序改名挪开（`*.stale-20261120`），nsh 按它自己的回退逻辑改用 `gui/.nsh/rust/target` 下的新程序，声明随即重新生成。`gui/target` 整个目录是切换前的遗留，当前工具链不再写入。
- Files: 无源码改动；机器上的 `gui/target/`（git 忽略）。
- Self-check: 改桥签名后看 `gui/.nsh/rust/description.json` 的修改时间是否跟着变；不变就查 `ls gui/target/debug/nsh-app-ss-gui-bridge-*`。在 cargo fork 与官方 cargo 之间来回切换之后尤其要看。

## 2026-11-24 - 市场安装完成后卡片停在「安装」，从卡片卸载又卸掉了同名的另一条技能

- Symptom: 市场页给一张卡点「安装」，通知带报「已安装 …」之后卡片仍是「安装」，详情列也没有「已安装」徽章；切 tab 或重新搜索后才变成「卸载」。变成「卸载」后再点，卸掉的是同名的另一条本地技能，刚装的那条还在。
- Root cause: 规范库里的同名目录已被别的来源占用时（本例是认领进来、软链已悬空的 `ui-ux-pro-max`），安装器按同名异源并存规则把新技能落成 `ui-ux-pro-max-nextlevelbuilder`，原名记在 `library.json` 的 `called`。桥的 `install_skill` 返回的是落盘名，读侧 `commitInstall` 拿它去匹配行名，匹配不到就不翻；页面安装后不重读，于是一直停在旧状态（域侧重读时按 `(source, called)` 判得对，CLI `skillstar find` 显示 `inst`）。卸载方向同理：读侧只传行名，桥按名卸载，删的是占用原名的那条。
- Fix: 读侧（市场页与发布者页各一份）成功后翻被操作的行 `skill.name`，落盘名对应的行一并翻；`uninstaller` 多带一个行的 `source`，桥 `Marketplace.uninstall_skill(source, name)` 先用 `ss_marketplace::snapshot::installed_folder_for` 解析落盘目录再卸。解析与「已安装」判定共用同一张索引（`InstalledIndex`）。
- Files: `crates/ss-marketplace/src/snapshot/{local_first.rs,mod.rs,tests/part9.rs}`、`gui/native/src/facades/marketplace.rs`、`gui/src/pages/marketplace/{readSide.ts,index.tsx,installIdentity.test.ts}`、`gui/src/pages/marketplace/publisher/{readSide.ts,index.tsx}`。
- Self-check: `cargo test -p ss-marketplace --locked part9`、`nsh test gui/src/pages/marketplace/installIdentity.test.ts`。改桥的 `install_skill` / `uninstall_skill` 签名或返回值时，两个读侧的 `commitInstall` 要一起看：身份是市场行，落盘名只是结果。

## 2026-11-24 - 市场多个技能同时安装，后点的卡把先点的卡的转圈顶停

- Symptom: 市场页连点两张卡的「安装」，第一张卡按钮上的转圈和阶段句在第二张开始后收起（右上角任务卡片两张都在）。先发起的那个装完，还会把仍在飞的另一张也解开，让它可以再点一次。
- Root cause: 读侧的忙碌状态是单值 `signal<string | null>`，只装得下一个技能名：第二次 `commitInstall` 直接覆盖，任一 promise 落地又无条件写回 `null`。发布者页有一份同构的读侧，写法相同。按项的等待（忙碌 / 刷新中 / 探测中）要以键集合记，单值只适用于整页一次一个的操作（账号的 `refreshingIds`、MCP 的 `probingSet` 是对的写法）。
- Fix: `busy` 改为 `ReadonlySet<string>`（技能名 → 在飞），每次整组替换新的 `Set`，空态共用 `NO_BUSY`；开始只加自己，结束只删自己；`commitInstall` 对在飞的技能直接返回。详情列的 `busy` 从「页内有任一在飞」改为「所选技能在飞」。
- Files: `gui/src/pages/marketplace/{readSide.ts,board.tsx,index.tsx,card.tsx}`、`gui/src/pages/marketplace/publisher/{readSide.ts,board.tsx,index.tsx}`、`gui/src/pages/marketplace/installBusy.test.{tsx,host.tsx}`。
- Self-check: `nsh test gui/src/pages/marketplace/installBusy.test.tsx`。写「转圈还在」的断言时注意：`IconSpin` 松开后会滑行到一圈结束才收起（最长 `TURN_MS` + `HOLD_MS`），紧跟在松开之后的 `app.shows("id:mk-spin-…")` 对已经被停掉的转圈同样为真，用例在回归下照样通过。先 `app.wait(TURN_MS + HOLD_MS)` 再断言，并用变异（把判定临时改回只认最后一个名字）确认用例会红。

## 2026-11-24 - `cargo run` 报 `No such file or directory`：huacnlee/cargo 的 `build.gc` 在 macOS 上把刚链接好的 `./target/debug/skillstar` 当孤儿删掉

- Symptom: `./dev.sh`（`git pull` + `cargo run -p ss-bin --bin skillstar --locked`）在 `Finished` 之后打印 `Cleaned 1 stale build unit, 244.2MiB freed (build.gc)`，随即 `could not execute process target/debug/skillstar (never executed)` / `No such file or directory (os error 2)`。构建本身全绿、不到 1s，`./target/debug/` 里只剩 `skillstar.d`。一小时内重跑正常，下一次 GC 放行（每小时至多一次）时又失败。
- Root cause: 本机的 `cargo` 是 `huacnlee/cargo` fork（`cargo -Vv` 带 `(huacnlee/cargo 0.103.0-1)`），产物本体在 `~/.cargo/targets/<包>-<hash>/debug/build/<crate>/<hash>/out/`，`./target` 里只是副本。macOS 上 cargo 用 `fs::copy`（`fclonefileat` 写时复制克隆，规避 Gatekeeper 竞态）放副本：独立 inode、`nlink == 1`、保留原始构建时刻的 mtime。fork 的 `collect_orphan_outputs` 靠 `nlink == 1` 判定「持有它的 build unit 已被回收」，再加上「mtime 早于 `build.gc.max-unused`（默认 1 天）且旁边有 `.d`」就删，并且跑在本次构建的 `link_targets` 之后、`output_depinfo` 之前。于是构建超过 1 天、本次无需重编的产物，会在构建末尾被删。同一判定覆盖 `./target/<profile>/` 顶层所有产物，`cargo build --release` 无需重编时其后的打包步骤同样拿不到产物（未单独实测）。
- Fix: 用户级 `~/.cargo/config.toml` 设 `[build.gc] max-unused = "3650 days"`，让 `./target` 里的产物不因年龄被判成孤儿；磁盘上限仍由 `max-size`（auto）/ `shared-max-size` / `projects-max-size` 兜底。不写进仓库的 `.cargo/config.toml`：官方 cargo 会把它报成 unused config key。上游 `main` 的 `collect_orphan_outputs` 与 0.103.0-1 相同，截至本日未修复。
- Files: `~/.cargo/config.toml`（机器配置，不在仓库内）。
- Self-check: `cargo -Vv` 带 `huacnlee/cargo` 时，确认 `~/.cargo/config.toml` 里有 `[build.gc] max-unused`。验证办法：临时加 `frequency = "always"` 强制每次构建都跑 GC，连跑两次 `cargo build -p ss-bin --bin skillstar --locked`，用 `stat -f '%l %Sm %N' target/debug/skillstar` 确认文件仍在，验证完删掉 `frequency` 行。`Finished` 后紧跟 `Cleaned N stale build unit(s) ... (build.gc)` 且可执行文件缺失时先查这里，不要去清 `~/.cargo/targets`。

## 2026-11-20 - 导入弹窗点击「继续在后台」触发 `potential infinite loop` 页面崩溃：共享看板命令型写方法自读自写泄漏订阅

- Symptom: 在「我的技能」导入弹窗等待超过 10s 后点击「继续在后台」（`parkImport()`），主内容区立即被 `<ErrorBoundary>` 接管并显示「页面渲染出现异常 / potential infinite loop: an effect keeps changing what it reads」，右上角角标同时残留「正在导入 / 正在准备仓库内容...」。
- Root cause:
  1. **命令型写方法未用 `untracked` 读自身信号**：`importModalState.ts` 的模块级 `effect` 在 `importParked()` 为真且处于扫描/安装阶段时同步调用 `putJob(...)`；而 `jobBoard.ts` 的 `putJob` / `endJob` / `dropJob` 先直接调用 `jobs()`（把 `jobs` 订阅进当前调用者 `effect`），随后立即调用 `jobs.set(...)` 写入新数组引用，导致该 `effect` 在同一响应式轮次内把自身标脏并无限重跑，触发 `nsh-js` runaway 保护抛错。
  2. **同类兄弟与收口细节**：`noticeBoard.ts`（`push`/`hold`/`release`/`showRestored`/`close`/`remove`/`dismissReplaceKey`）与 `chrome/dialog.tsx`（`openConfirm`/`close`/`closeConfirm`）也以同样方式在命令型写方法中直接读取自身状态信号；`jobBoard.ts` 的 `endJob` 在检查 `!job || job.done` 前清除了自动关闭定时器、`dropJob` 在目标不存在时仍构造新数组；`importModalState.ts` 的 `revealParkedImport()` 在 `effect` 内未用 `untracked` 读取 `importModalOpen()`，且 `phase === "completed"` 分支未复位 `importParked.set(false)`。
- Fix:
  - `gui/src/shell/jobBoard.ts`、`gui/src/shell/noticeBoard.ts`、`gui/src/chrome/dialog.tsx`：保留读接口追踪订阅语义，全部命令型写方法改用 `untracked(...)` 读取自身状态数组；`dropJob` / `close` / `closeConfirm` 仅在长度变化时写回；`endJob` 先检查 `!job || job.done` 再清定时器。
  - `gui/src/pages/my_skills/importModalState.ts`：`revealParkedImport()` 改用 `untracked(importModalOpen)`，`phase === "completed"` 分支补上 `importParked.set(false)`。
- Files: `gui/src/shell/{jobBoard.ts,noticeBoard.ts}`、`gui/src/chrome/dialog.tsx`、`gui/src/pages/my_skills/{importModalState.ts,importModalSlot.test.tsx}`、`docs/errors.md`。
- Self-check: `nsh check gui`、`nsh test gui/src/pages/my_skills/importModalSlot.test.tsx`、`nsh test gui/src/shell/desktopShell.test.tsx` 与 `nsh test gui`；所有在 `effect` 中可被调用的共享状态看板命令型写方法，读取自身状态信号时一律包裹 `untracked(...)`，仅对外暴露的读接口保留追踪订阅。

## 2026-11-19 - 账号后台自动刷新对瞬时错误刷屏霸占、单账号/全冷却停摆，且底层网络错误与系统代理变化被吞掉

- Symptom: 某个账号额度请求连续传输失败时，日志每隔约 50 秒重复打印同一账号的 `quota read failed; keeping the last snapshot` 并带上无底层细节的 `error sending request for url (...)`；其它健康账号长时间不被轮询；同时在单账号或全员冷却情况下调度器可能停止唤醒，且系统代理变更后复用连接池仍持续报错。
- Root cause:
  1. **瞬时错误固定 15s 冷却 + LRU 不记失败尝试时刻**：`autoRefresh.ts` 对 `transient` 错误固定冷却 `15_000ms` 且不更新尝试时间，而 `service.rs` 失败时保留旧快照 `fetched_at`；当步进 `Δt > 15s`（如默认 `300s / 6 ≈ 50s`）时，同一失败账号每次 tick 都已出冷却且时间戳最旧，连续霸占 LRU 队首并饿死其余账号。
  2. **调度器扣除在途账号与全冷却直接停摆**：`scheduleNext` 把 `inFlight` 账号从 `eligibleCount` 扣除并在 `eligibleCount === 0` 时调用 `clearTimer()`，导致多账号分母少算、单账号首 tick 即停摆，以及全员冷却后无人唤醒。
  3. **吞掉 `Error::source()` 链**：`usage/fetch/mod.rs`、`oauth/token.rs`、OAuth agents 与 `network_doctor.rs` 仅格式化 `reqwest::Error` 顶层字符串（`error sending request for url (...)`），丢失了超时、DNS、代理拒绝、TLS、连接重置等源错误链。
  4. **共享 HTTP 客户端过期系统代理与连接池无失效接口**：`SHARED_PROBE_CLIENT` 仅按 `ProxyConfig` 指纹缓存，系统代理在运行期切换或连接池异常后，传输失败从不失效重建客户端。
- Fix:
  - `gui/src/pages/accounts/autoRefresh.ts`：引入 `computeBackoffMs` 对 `transient`（15s 起）与 `rate_limited`（60s 起）统一指数退避至 10 分钟；`AutoRefreshSlot` 增加 `lastAttemptedAt`，`pickNextLruAccount` 按 `max(lastAttemptedAt, lastRefreshedAt) ?? fetchedAt` 轮转；`scheduleNext` 不再扣除在途账号，并在全员冷却时定于最早 `cooldownUntil` 唤醒。
  - `crates/ss-core/src/infra/http_client.rs`：新增 `invalidate_probe_http_client()` 与 `format_error_chain()`；`crates/ss-core/src/config/network_doctor.rs` 改用 `format_error_chain`。
  - `crates/ss-accounts/src/{usage/fetch/mod.rs,oauth/token.rs,oauth/agents/{antigravity,grok,kiro,zcode}.rs}`：传输失败时调用 `invalidate_probe_http_client()` 并输出完整错误链；`crates/ss-accounts/src/service.rs` 的警告日志补充 `agent` 字段。
- Files: `docs/features/accounts/README.md`、`docs/errors.md`、`crates/ss-core/src/infra/http_client.rs`、`crates/ss-core/src/config/network_doctor.rs`、`crates/ss-accounts/src/{service.rs,usage/fetch/mod.rs,oauth/token.rs,oauth/agents/{antigravity,grok,kiro,zcode}.rs}`、`gui/src/pages/accounts/{autoRefresh.ts,accounts.test.tsx}`。
- Self-check: `cargo test -p ss-core --locked -- http_client`、`cargo test -p ss-accounts --locked`、`nsh check gui`、`nsh test gui/src/pages/accounts/accounts.test.tsx`；调度器单测需验证瞬时错误指数退避、失败后让出 LRU 队首以及单账号/全冷却保活不清空定时器。

## 2026-11-18 - 侧栏折叠与深浅主题切换卡顿延迟：定向过渡节流、保活页二次布局级联与滚动条/菜单同步重建

- Symptom: 点击侧栏底栏「折叠/展开」（`sidebar-collapse`）与「切换背景样式」（`sidebar-theme`）按钮时出现明显延迟与掉帧（macOS 实测折叠约 550–590ms、主题切换约 260–370ms 且伴随多帧掉帧与两段跳变）。
- Root cause:
  1. **折叠触发方向切换动画 + `FRAME_BATCHES` 节流**：`ModeSwitcher`（`SliderSegmented`）在折叠时翻转 `vertical`（`translateX` ↔ `translateY`、`scaleX` ↔ `scaleY`）却仍挂着 `200ms`/`250ms` `transform` 过渡，使 `nsh-platform-macos` 进入 `defers_batches()`（每帧仅应用 `4ms` `FRAME_BATCHES` 队列），把后续布局批延后多帧；同时 `BrandRow` / `SkillsNavRow` / `AccountsProviderMenu` / `SegmentPill` 用 `<If>` 反复销毁并重建数十个 `<Text>` 节点，且默认 `skills` 模式下仍同步挂载并更新隐藏的 `AccountsProviderMenu`。
  2. **跨保活页 `onLayout` 二次布局级联**：折叠改变主面板宽 `124px` 后，`MySkills` / `Marketplace` / `SkillCards` / `Accounts` / `Settings` 全部保活页在下一帧收到 `onLayout` 写入各自 `paneWidth`，不仅迫使隐藏页同步重算与重排 `<List>`，还让激活页滞后一帧再重算列宽造成两段跳变。
  3. **主题切换重建滚动条与同步菜单/写盘阻塞**：`installScrollbarTheme()` 在 `effect` 内随主题调用 `Scrollbar.setTheme()`，每次切主题销毁并重建全部 `<Scroll>` / `<List>` 滚动条视图与动画节点；`desktopShell.ts` 的 `Menu.setApplicationMenu` 与 `Shell.tsx` 的 `Settings.loadPrefs/savePrefs` 在点击同一帧同步执行，`setThemeMode()` 也未对同值幂等去重。
- Fix:
  - `chrome/segmented.tsx` 仅在同方向切换选中项时启用 `motionTransition()` / `stretchTransition()`，方向翻转零帧落位；`Sidebar.tsx` / `skillsNav.tsx` / `pages/accounts/rail.tsx` / `chrome/segmented.tsx` 用 `display: "none"` 保活标签节点，并惰性挂载 `AccountsProviderMenu`。
  - `shell/nav.ts` + `Shell.tsx` 测量根宽导出同步 `shellPanelInnerWidth()` 与门控 `createPaneWidth()`，让激活页在首帧直接拿到新宽度、隐藏保活页完全跳过 `onLayout` 与 `<List>` 重算。
  - `services/themeMode.ts` 为 `setThemeMode()` 增加幂等守卫，并将 `installScrollbarTheme()` 改为启动时单次注册 `bg-muted-foreground/35`（跟随 `setColorScheme` 自动换色、不再销毁重建滚动条）；`desktopShell.ts` 与 `Shell.tsx` 将后续 `Menu.setApplicationMenu` 和 prefs 持久化合并延迟到下一事件循环。
- Files: `gui/src/chrome/segmented.tsx`、`gui/src/shell/{nav,desktopShell}.ts`、`gui/src/shell/{Shell,Sidebar,skillsNav}.tsx`、`gui/src/services/themeMode.ts`、`gui/src/pages/accounts/{rail,views,index}.tsx`、`gui/src/pages/my_skills/canvas.tsx`、`gui/src/pages/marketplace/{board,index}.tsx`、`gui/src/pages/skill_cards/index.tsx`、`gui/src/pages/settings/index.tsx`、`gui/App.test.tsx`。
- Self-check: 跑 `nsh check gui`、`nsh test gui/App.test.tsx` 与 `nsh test --trace` 检查 `press(sidebar-collapse)`（节点数零增减、无 `FRAME_BATCHES` 拖尾）与 `press(sidebar-theme)`（无 `Scrollbar` `Delete`/`Create`）；`SliderSegmented` 禁止在 `vertical` 翻转时触发位移/拉伸过渡，保活页 `paneWidth` 一律经 `createPaneWidth` 门控。

## 2026-11-18 - 账号页与托盘弹窗卡顿：无虚拟化全树重建、隐藏保活子树空转与高频子进程/读写锁

- Symptom: 账号数量较多（如 50–120 个）时，账号工作台勾选、单卡刷新、切换视图与滚动掉帧卡顿，托盘「全部刷新」甚至冻结主线程数秒，切回别的页面后后台自动刷新仍持续卡住主交互。
- Root cause:
  1. **`nsh` 视图抖动与缺虚拟化**：三态视图把全部账号挂在非虚拟化 `<Scroll>` + 内联 `{arr.length > 0 ? ... : ...}` / `{cond ? ... : null}` / IIFE / 裸 `.map()` 里——在 `nsh` 中，普通 JSX 三元表达式和 IIFE 编译为 `insert(parent, () => ...)`，任一被追踪信号更新（勾选、搜索、`refreshingIds` 变化、单卡刷新）哪怕条件真假未翻也会整块销毁并重建 `<Scroll>` 与整组卡片/图标节点；`Compact`/`List` 未加行级 `computed` 与 `Set` 查表，且列表状态切换或单行刷新后整表调用 `load()`/`reconcileLive()` 全量替换数组触发 `O(N²)` 重建。
  2. **隐藏保活子树与共享运行时空转**：`Shell` 按 `opacity` 保活的 `AccountsPage` 与 `hide()` 保活的 `<Window id="quota-popover" kind="popup">` 共享同一套 JS 响应式运行时与原生布局引擎；切走页面或收起弹出窗后，两个界面仍继续订阅 `sharedAccountsState`，伴随 `IconSpin` 提前注册计时器/`CADisplayLink`、`Tray.set` 订阅整份 `accounts()` 快照以及无冷却节流的切回/弹窗对账风暴，持续制造后台布局与 AppKit/Win32 重绘开销。
  3. **`ss-accounts` 与同步偏好读写阻塞**：`encryption_key()` 每次加解密重复派生密钥（冷路径触发 `machine_uid` 子进程 `ioreg`）；`reconcile` 按指纹对账与无效记录清理遍历解密全部 `records/*.json` 而未利用索引指纹；`vscdb` 只读探测走带 `CREATE TABLE` 的可写打开与长 `busy_timeout`；`AgentRefreshLock` 跨约 20s 额度 HTTP 请求持有，阻塞切号写入；JS 线程同步调 `Settings` facade 直接写盘 `gui_prefs.json`。
- Fix:
  - 工作台三态视图全部迁入 `<List>` 虚拟化（`AccountGridView`/`AccountCompactView` 按视口列宽打包行，`AccountListView` 按 `id` 键控）与 `<If>` + 键控 `<Each>`，行内用 `computed` + `ReadonlySet` 把单卡/勾选更新收敛到单行；`state.ts` 改为原位 DTO 补丁与分批合并刷新，去掉冗余整表 `load()`。
  - `AccountsWorkbench` 用 `pageActive()`、`QuotaPopoverPanel` 用 `active` 在隐藏时冻结后台订阅与 `IconSpin`（`IconSpin` 延后到首次 `spin === true` 才创建计时器门控），`Tray.set` 改仅追踪布尔 `hasAccounts`，并给弹窗/恢复同步加冷却节流。
  - `ss-accounts` 缓存 `encryption_key()`、索引 `IndexEntry` 写入非敏感令牌指纹供对账命中免解密、并行化 `reconcile`、`vscdb::open_read_only` 免建表只读打开、`AgentRefreshLock` 收窄到令牌刷新与落盘阶段、共用 Tokio runtime；`Settings` 偏好写入增加缓存并转到后台队列线程持久化。
- Files: `gui/src/pages/accounts/{index,views,card,meters,toolbar,selectionBar,rail,quotaPopover,quotaPopoverParts,quotaPopoverMeters,quotaPopoverAlternates}.tsx`、`gui/src/pages/accounts/{state,addFlow,autoRefresh,logic,quotaPopoverLogic}.ts`、`gui/src/chrome/feedback.tsx`、`gui/src/shell/{residentWindow,desktopShell,trayQuotaWindow}.ts*`、`gui/native/src/facades/settings.rs`、`crates/ss-accounts/src/{crypto,store,reconcile,service}.rs`、`crates/ss-accounts/src/oauth/rt.rs`、`crates/ss-accounts/src/switch/vscdb.rs`。
- Self-check: 跑 `nsh test --trace gui/src/pages/accounts/accounts.test.tsx` 与 `quotaPopover.test.tsx` 关注 `ops`/`mount items`，列表页组件内禁止用裸 JSX 三元或 `.map()` 包裹重组件子树（改用 `<If>` + `<List>`/`<Each>`）；保活页与隐藏 `<Window>` 必须对共享后台状态做活跃态门控；`ss-accounts` 读路径禁止批量解密所有记录或跨网络 I/O 持写锁，跑 `cargo test -p ss-accounts --locked`。

## 2026-11-18 - 其余页面与公共壳/chrome 首屏膨胀、折叠/切页重建与 JS 线程阻塞

- Symptom: 启动时首屏即挂载全部页面并发起多个桥接加载；侧栏折叠、切页、分段切换、卡片操作及设置/MCP/项目页大列表仍触发整子树重建与明显卡顿；`Pulse` / `IconSweep` / `Alert` / `DetailFooter` 在切换主题或数据更新时出现颜色冻结或数值不跟随；空闲状态下后台仍有常驻计时器唤醒。
- Root cause:
  1. **启动全量挂载与首帧零宽陷阱**：`Shell.tsx` 启动时一次性渲染全部 8 个保活页面并触发 `Marketplace` / `Projects` / `Settings` 初始读盘；`SettingsColumn`（`settings/index.tsx`）按 `paneWidth() < SETTINGS_NAV_MIN_PANE` 懒挂分区时未加 `paneWidth() > 0` 守卫，导致 `onLayout` 前初始 `0` 宽被判为窄屏而首帧全挂 6 个分区；跨页事件总线在非激活页也直接触发重载与双刷新。
  2. **共用控件重建、无虚拟化与海量预置 `<Tip>`**：`SliderSegmented`、`SkillsNav`、`Sidebar`（`BrandRow`/`ModeSwitcher`/`SidebarFooter`）及 `AgentRail` 在 `.map()` 或 `<If>` 内读取动态状态或直接传值，导致折叠、切页、切 tab 或单槽切换时整组销毁重建；`AgentRail` 与工具栏为每个槽位预建未显示的 `<Tip>` 节点；`MCP` 列表/商店/发现条、`Projects` 左栏、`Translation` 模型菜单及 `Settings` 83 个智能体行缺少 `<List>` 虚拟化或行级 `computed` 收窄；`translation.ts` 的 `t()` 每次调用做 `.split(".")` 遍历。
  3. **空转计时器与组件体一次性求值冻结**：`JobBand` 无任务时仍常驻 1s `setInterval`；`NoticeBand` 对非撤销通知仍常驻 100ms 轮询；`Pulse`、`IconSweep`、`Alert`、`ConfirmCard` 与 `projects/detail.tsx` `DetailFooter` 在组件体顶层一次性调用 `paletteToken()`/`toneSurface()`/计数，在 `nsh` 单次执行模型下导致切主题或变更后滞留旧值。
  4. **JS 线程同步原生阻塞与全目录扫描级联**：`settings_storage::about_snapshot` 同步拉起 `git`/`gh` 子进程；`AgentRegistry` 在轻查询路径反复扫描 83 个目录且未并行化；`Marketplace` 重复初始化运行时并阻塞异步线程；`ss-mcp-hub` 每次变更重扫 36 个智能体与发现目录；`ss-core::translation` 每次读密钥与写配置同步碰盘；`settings*` 配置读写缺少文件戳缓存与后台写队列。
- Fix:
  - `Shell.tsx` 改为按 `mountedPages` 首次访问懒挂载并保活，把轻量 `Settings.loadPrefs()` 播种与未访问设置页前的主题持久化前移至壳层；各页接入 `pageActive()` 门控、`refreshDirty` 延后重刷与原位增量合并；`SettingsColumn` 补充 `paneWidth() > 0` 守卫，仅首帧挂载当前分区。
  - `Sidebar.tsx` 用 `flexDirection` 翻转与单一 `SliderSegmented`/`BrandMark` 消除折叠重建；`skillsNav.tsx` 与 `chrome/segmented.tsx` 把动态读移入行内并走键控 `<Each>`；`AgentRail`、`toolbar.tsx` 与 `barMenu.tsx` 改为悬停按需挂载 `<Tip>`；`repoAvatar.tsx` 用 `<If>{(uri) => ...}</If>` 去重解析；`mcp/`、`projects/`、`settings/sections/translation.tsx` 补齐 `<List>` 虚拟化与按行 `computed`/`ReadonlySet`；`services/translation.ts` 预展平双语字典为 O(1) `Map`。
  - `jobBand.tsx` 仅在存在进行中任务时开启 1s 计时并用 `<Each key={(j) => j.id}>`；`notify.tsx` 对定长通知改用单次 `setTimeout`，仅非钉住撤销条跑 100ms 倒计时；将 `Pulse`、`IconSweep`、`Alert`、`ConfirmCard` 与 `DetailFooter` 的颜色/状态求值移入 JSX/访问器函数。
  - Rust 侧：`crates/ss-skills` 新增零磁盘扫描的 `list_profile_specs()` 并并行化 `into_profiles()` / `intake::scan()`；`crates/ss-app/src/storage_maintenance.rs` 合并单次遍历并并行扫描；`gui/native/src/facades/{marketplace,marketplace_publisher,projects,settings_agent_connections,settings_storage,my_skills*,skill_cards*}.rs` 将阻塞盘/进程/网络工作移入 `blocking(...)` 并并发探测；`crates/ss-mcp-hub` 增加 `LibraryDelta` 增量返回；`crates/ss-core/src/translation` 与 `settings{,_network,_updates}.rs` 增加缓存与合并后台写线程。
- Files: `gui/src/shell/{Shell,Sidebar,skillsNav,notify,jobBand}.tsx`、`gui/src/shell/jobBoard.ts`、`gui/src/chrome/{segmented,agentRail,repoAvatar,toolbar,barMenu,feedback,alerts,dialog}.tsx`、`gui/src/services/{translation,themeMode}.ts`、`gui/src/pages/{my_skills,marketplace,skill_cards,projects,mcp,settings}/**`、`gui/native/src/facades/{my_skills*,skill_cards*,marketplace*,mcp_hub,projects,settings*,translation}.rs`、`crates/ss-skills/src/{agents,projects,local_skill/intake.rs}`、`crates/ss-mcp-hub/src/**`、`crates/ss-core/src/translation/**`、`crates/ss-app/src/storage_maintenance*.rs`。
- Self-check: 跑 `nsh check gui`、`cargo test --workspace --locked`、`nsh test gui` 与 `bash scripts/internal/check_file_size.sh`；新增页面或列表遵循 `Shell` 懒挂载 + `pageActive()` 门控 + `<List>`/`<Each>`/`<If>`，禁止在组件体顶层求值 `paletteToken()` 或把依赖 `onLayout` 的响应式阈值直接写成 `paneWidth() < THRESHOLD`（必须加 `paneWidth() > 0`），facade 层禁止在 JS 同步函数或 Tokio worker 中直接执行目录全扫、子进程探测或同步写盘。

## 2026-11-17 - 状态栏 / 托盘额度弹出窗每次点击有约 250ms 明显延迟

- Symptom: 点击 macOS 顶部菜单栏图标时，额度弹出窗需要约 250ms 才显现，交互有明显卡顿感。
- Root cause: ① `<Window id="quota-popover">` 包裹在 `<If when={trayPopoverOpen()}>` 内且开启了 `closeOnBlur` / `closeOnEscape`，每次收起都会彻底销毁原生 `NshPanel` 与已解码的 `<AgentIcon>` 纹理；下次点击触发 `nsh-platform-macos` 的 `open_window`，被首帧等待门禁（`image::wait_for_frame` + `surface::after(250ms, first_frame)`）阻塞显示；② 点击回调在 `focus()` 之前同步发起了 `reconcileLive()` 与 `refreshStale()`，且列表未使用 `<Each>` 按 `agentId` 保活，导致展开同一帧内状态抖动重建全部卡片节点。
- Fix: 启动后静默预热 `<Window id="quota-popover">` 并立即 `hide()`（将窗口状态切为 `Hidden`，使 250ms `first_frame` 不自动置顶抢焦点），收起时走 `WindowRef.hide()` 保活而非销毁窗口（配合 180ms 失焦防抖避免点击状态栏图标自身收起时重开）；点击时先同步 `setBounds` + `focus()` 零延迟上屏，下一帧（`setTimeout 16ms`）再异步对账与补刷，面板列表改用 `<Each key={(g) => g.agentId}>` 原地保活。
- Files: `gui/src/shell/{residentWindow.ts,trayQuotaWindow.tsx}`、`gui/src/pages/accounts/quotaPopover.tsx`。
- Self-check: 高频呼出型辅助 `<Window kind="popup">` 应采用 `hide()` / `focus()` 保活复用，禁止用 `<If>` 或 `closeOnBlur: true` 反复销毁重建原生窗口。

## 2026-11-17 - 展开额度菜单却把主窗口一并带到前台：`focus()` 让 AppKit 为了给面板键盘而激活整个 App

- Symptom: 在别的 App 里点菜单栏图标（或按 ⌥⇧Q）展开额度面板，SkillStar 的主窗口（本来只是压在别的 App 后面）跟着跳到最前面，菜单栏也变成 SkillStar 的；用户要的是「只展开菜单」。
- Root cause: 面板用 `WindowRef.focus()` 呈现。`focus()` 即使窗口属性是 `activate: false`（AppKit 侧因此带 `NSNonactivatingPanel` 掩码）仍会 `makeKeyAndOrderFront`；应用不在最前时，AppKit 为了让这个窗口成为 key window 会激活整个应用，激活就把该应用所有可见窗口（主窗口）带到其它 App 前面。nsh 0.5.1 没有「成为 key 但不激活应用」的 API，`show()` 才是「orderFrontRegardless、不激活、不抢键盘」的那条路。
- Fix: `presentTrayQuotaPopover()` 按「应用是否已在前台」分岔——`focusedWindow() !== null`（已在最前）用 `focus()`，否则只 `show()`；同时在 `installDesktopFeatures` 的 lifecycle 回调里补一次「回到 SkillStar 就收起面板」，因为非激活呈现时收不到失焦。
- Files: `gui/src/shell/{residentWindow.ts,desktopShell.ts}`。
- Self-check: 真机上在别的 App 里按 ⌥⇧Q，同时用 `for i in $(seq 1 300); do n=$(lsappinfo info -only name "$(lsappinfo front)" | head -1); printf '%s %s\n' "$(date +%H:%M:%S)" "$n" >> /tmp/front.log; sleep 0.1; done` 采样最前面的 App：面板展开期间最前面的 App 必须仍然是原来那个（改动前会变成 skillstar）。无头测试驱动不了窗口激活，这条只能真机验。
- 后续：由于后台 `show()` 非激活呈现（以及 macOS `NonactivatingPanel` 样式）在点击其它 App、桌面或菜单栏空白处时不会触发 `onFocusChange({ focused: false })`，外点收起由 `gui/native/src/popover_dismiss.rs` 在 `trayPopoverOpen()` 为 `true` 期间挂载 macOS 全局与本地 `NSEvent` 鼠标按下监听处理（经 `Settings.wait_popover_outside_click` / `cancel_popover_outside_click` 接入 `TrayQuotaWindow`）。不要将 macOS 后台唤起改回 `focus()`，也不要移除该外点监听。

## 2026-11-17 - 额度下拉窗的卡片列表被裁掉半张卡、滚轮无处可滚：滚动容器按组数阈值挂载

- Symptom: 状态栏 / 侧栏的全局额度下拉窗里最后一张卡片在底栏上方被切断（卡片尾部的内边距与描边看不见），指针悬停在卡片上滚轮与触控板都没有反应；换一组账号（更多 Agent）后同样的面板却能滚。
- Root cause: 内容区用 `groups().length > 3 || 展开备选` 决定挂不挂 `<Scroll>`，其余情况退回裸 `<View>`。组数少但单卡窗口多（例如 Antigravity 一张卡里四个模型组窗口）时内容仍高于视口，外框 `overflow: "hidden"` 直接裁切，没有滚动容器，滚轮和触控板都无处可滚。可滚与否只能由「内容高度 vs 视口高度」决定，不能由数据组数近似。
- Fix: 内容区一律挂 `<Scroll>`；视口框写明确上限 `QUOTA_POPOVER_BODY_MAX_H = 392`（短内容仍收缩到内容高度，弹出窗不留空白），面板上限改为常量推导 `QUOTA_POPOVER_MAX_H = 40 + 392 + 34 + 2 = 468`，顶栏 / 底栏高度也用同一组常量，避免几何漂移。回归测试用「单组」「五组长卡片」两种样本断言滚动容器存在、面板贴住上限、列表能拖动。
- Files: `gui/src/pages/accounts/{quotaPopover.tsx,quotaPopoverLogic.ts,quotaPopover.test.tsx,quotaPopover.test.host.tsx}`。
- Self-check: `nsh test gui/src/pages/accounts/quotaPopover.test.tsx`（`popover body is a scroll box for every group count and never clips the card list` 去掉无条件 `<Scroll>` 会以「单组也必须有滚动容器」失败）。判断一个限高列表能不能滚，只看它有没有滚动容器与真实滚动范围，不要用组数 / 行数阈值近似。

## 2026-11-17 - 被 SIGTERM 结束的 Antigravity 2.32.1 之后 `open -a` 拉不起来

- Symptom: 用 `kill -TERM` 让 Antigravity 退出（它自己打印 `Got signal terminated, shutting down`，退出是干净的），随后 `open -a /Applications/Antigravity.app` 与 `open -b com.google.antigravity` 都返回 0，但客户端要么完全不出现，要么由 launchd 拉起约 20ms 后 `termination reported by launchd (0, 0, 0)` 结束；`~/Library/Logs/Antigravity/main.log` 没有新的启动横幅（死在打日志之前），无崩溃报告。
- Root cause: 未定论。候选：launchd 对同一 bundle 短时间反复拉起的节流、或 sidecar 关闭时序留下的启动前状态。已排除：代码签名与公证（`codesign --verify` / `spctl` 均通过）、自动更新（`Up to date (2.32.1)`）、端口占用（62420 已释放）、`SingletonLock` 残留（没有）、`DevToolsActivePort`（删掉后仍不行）。
- Fix: 这条故障留下的规则是**不要**用 `kill -TERM` / `kill -KILL` 结束 Antigravity；需要重启时用客户端自己的退出（macOS ⌘Q、Windows 关窗口）再打开。切号本身不自动重启客户端（[D-121](./decisions.md) 撤销 D-120）；自 [D-131](./decisions.md#d-131切号后给一键重启客户端重启是一段独立脚本修订-d-121) 起账号页在切换成功后给一枚「重启客户端」按钮，走的是同一条 AppleScript 优雅退出，同样不强杀。
- Files: `crates/ss-accounts/src/switch/{client_restart.rs,client_restart_macos.rs}`（D-131 的一键重启；D-120 的 `antigravity_client.rs` 已按 D-121 删除）。
- 后续：真机上一次「AppleScript 优雅退出 → 拉起 → 连续存活 ≥2 秒」曾验证通过，D-131 的脚本 2026-12-08 又用系统「计算器」当替身实跑过同一串步骤（Antigravity 本身没重跑）。手工排查「客户端起不来」的顺序：`pgrep -x Antigravity` → `tail ~/Library/Logs/Antigravity/main.log` → `log show --predicate 'process == "launchd" OR process == "runningboardd"'` 找 `termination reported by launchd`；受限宿主里 `open -a` 返回 0 却不启动时，`osascript -e 'tell application "Finder" to open POSIX file "<bundle>"'` 可以救回来（同样的道理：别先杀进程）；一键重启没把客户端拉起来时也会走这一级。点「重启客户端」后客户端没退：`ps -axo pid=,comm= | grep Antigravity.app` 看还剩谁；报的是「closed, but some of its processes are still running」则是窗口关了、应用包里还有进程没随它退出（同一条 `ps` 看是哪一个；写回旧会话的 sidecar `language_server` 最可疑）——这时账号没核对、客户端被原样打开，得先弄清那个进程为什么不随窗口退出，一键重启才帮得上忙（这条在 Antigravity 上还没真机见过，只有注入式测试）；退出被系统拒绝时，报错里直接带系统原因（没给「自动化」授权是 `-1743`），放行标记与脚本输出的目录 `~/.skillstar/runtime/client-restart/` 在重启结束时就删了。

## 2026-11-17 - Antigravity 2.x 不建 state.vscdb，切号被误判成「客户端没登录过」

- Symptom: 账号页点「切换」立刻失败，红色提示 `client credential unavailable: Antigravity's state.vscdb is not at …/Antigravity IDE/User/globalStorage/state.vscdb: start Antigravity once, sign in, then switch`，而客户端明明已登录、额度也在正常刷新。
- Root cause: Antigravity 桌面端 2.x 把用户数据目录换成 `~/Library/Application Support/Antigravity`，会话只放 macOS 钥匙串 `gemini/antigravity`（sidecar `language_server` 用 go-keyring，回退 `jetski-standalone-oauth-token`），既不创建也不读旧版 IDE 的 `state.vscdb`。切号写入层却把「vscdb 文件存在」当成客户端已登录的前置条件，于是在唯一权威落点（钥匙串）就在眼前时直接拒绝，一处都没写。
- Fix: `switch/antigravity.rs` 把 vscdb 投影改成「文件在场才写」，缺它不再失败；提交校验改成钥匙串回读同一 refresh_token（vscdb 在场时两处都校验）。钥匙串载荷按客户端原载荷合并，保留 `writer_id` / `token.expires_in` 这类客户端自有字段，只覆盖 token 与 `id_token_email`。macOS 非沙箱之外（Windows/Linux、沙箱）仍要求旧版 `state.vscdb`，因为那些平台的系统凭据通路尚未实现。
- Files: `crates/ss-accounts/src/switch/{antigravity.rs,antigravity_credential.rs,antigravity_tests.rs}`。
- Self-check: `cargo test -p ss-accounts --locked -- switch::antigravity`（`a_client_without_a_state_database_switches_through_the_keychain` 与 `a_switch_keeps_the_fields_the_client_put_in_the_keychain` 任一改动回退都会失败）。任何「客户端没登录过」类的硬前置，先核对客户端当前版本是否还写那个文件，不要只按旧版布局推断。
- 后续：客户端只在启动时读凭据（`compositeTokenStorage` 从钥匙串加载一次），运行中改写钥匙串不会热加载，它自己刷新令牌时还会写回旧会话。切号本身不动客户端；要重启才生效，由用户决定何时重启——自 D-131 起账号页在切换成功后给「重启客户端」的一键入口（[D-121](./decisions.md) 撤销了 D-120 的自动重启，[D-131](./decisions.md#d-131切号后给一键重启客户端重启是一段独立脚本修订-d-121) 修订为点了才做）。

## 2026-11-17 - 账号页自动刷新写成浏览器式存储：`nsh check gui` 13 条类型错，`nsh build` 却是绿的

- Symptom: `nsh check gui` 报 13 条 `Cannot find name 'localStorage'` / `Cannot find name 'document'`，全部集中在一个新页面文件；同一份代码 `nsh build` 成功、`cargo run` 也能起来，容易误判成「构建没问题」。
- Root cause: nsh 的 JS 环境没有 DOM。`gui/.nsh/tsconfig.json` 的 `lib` 只有 `ES2023` + `ESNext.Disposable`，`globals.d.ts` 开头写明「there is no DOM」。按浏览器习惯用 `localStorage` 存偏好、用 `document.visibilityState` 暂停轮询，在类型层根本不成立。nsh 给的全局是 `setTimeout` / `setInterval` / `queueMicrotask` / `requestAnimationFrame` / `atob` / `btoa` 这些（`window` 是 nsh 自己的桌面窗口 API，不是 DOM 的 `window`）。
- Fix: 跨重启的偏好落 `~/.skillstar/config/gui_prefs.json`（`gui/native/src/facades/settings.rs` 的 `Settings` facade，页面侧接缝 `gui/src/pages/accounts/prefs.ts`）；窗口可见性没有对应 API，也不需要——关闭主窗口只是隐藏，进程与后台唤醒继续（[D-115](./decisions.md)）。
- Files: `gui/src/pages/accounts/autoRefresh.ts`、`gui/src/pages/accounts/prefs.ts`、`gui/native/src/facades/settings.rs`。
- Self-check: 代码里不应出现 `localStorage` 或 `document.`，只有注释可以提到它们（`autoRefresh.ts` / `prefs.ts` 头部的说明就是注释）。**`nsh build` 不跑类型检查**，判断 TS 是否成立只认 `nsh check gui`；两者的分歧本身就是这条故障的信号。

## 2026-11-17 - 卡组 rail 点亮后技能页的 Agent 图标仍全灰

- Symptom: 卡组卡片底栏点亮某个 Agent（成员技能已落盘链接，CLI `skillstar list --json` 能读到 `agents`），切回「技能」页同几张卡的 Agent 图标仍是灰的；只有重启应用才恢复高亮。
- Root cause: Shell 每页只挂载一次（keep-alive），技能页的 `agentLinks` 只在自身 `refresh()` 时重读；卡组卡片的 rail 点击只刷新了卡组页，没有发 `groupsChanged`，技能页于是继续画启动时的快照。卡组详情列的链接任务一直有发这个频道，卡片底栏这条路径漏了。
- Fix: 卡组卡片 rail 任务的收尾（全部成功、部分失败回滚、异常三条路径都走 `finally`）统一发 `groupsChanged`；技能页与卡组页都订阅该频道并重载自己的快照。
- Files: `gui/src/pages/skill_cards/index.tsx`、`gui/src/shell/events.ts`。
- Self-check: `nsh test gui/src/pages/skill_cards/deckRailSync.test.tsx`（去掉这次 publish 会以超时失败）。任何跨页写入后另一页画面不跟随，先查这次写入有没有在 `shell/events.ts` 的频道上通知对方重载，而不是指望切页重挂载。

## 2026-11-16 - 仓库已扫描完成但导入框一直转圈

- Symptom: 仓库扫描或技能安装完成后，导入框仍停在进度界面，例如 `citrolabs/ego-lite` 无法进入技能选择。
- Root cause: 进度泵等待通道断开，却通过取消用的 facade 克隆持有通道发送端，工作线程结束后通道仍保持打开。
- Fix: 只有工作线程持有发送端的强引用；进度 sink 持有弱引用，让工作结束时进度泵退出，同时保留取消句柄。
- Files: `gui/native/src/facades/my_skills_import.rs`。
- Self-check: `cargo test -p ss-gui-bridge --locked progress_channel_closes_after_worker_finishes`；在 nsh 应用中扫描仓库并确认进入技能选择。

## 2026-11-16 - Antigravity 账号刷新缺少 OAuth client secret

- Symptom: 未手工配置 OAuth 客户端时，Antigravity 账号令牌到期后刷新报缺少 client secret。
- Root cause: 默认配置只有客户端 ID 和 secret 占位串，登录和换票都无法使用。
- Fix: 内置公开的桌面客户端配置，自定义客户端 ID 仍需提供对应 secret；保留现有配置覆盖。
- Files: `crates/ss-accounts/src/oauth/agents/antigravity_config.rs`。
- Self-check: `cargo test -p ss-accounts --locked antigravity`。

## 2026-11-16 - Cursor 本地导入拿到 `cursor-safe-storage:v1:` 密文，导致无法解析 user_id 与额度

- Symptom: Cursor 本机导入后卡面显示「当前」和邮箱，但一直提示「暂无额度数据」且缺少套餐档位。
- Root cause: Cursor 3.29+ 默认开启 `cursor.storage.authTokenEncryptionAtRest = true`，将 `state.vscdb` 中的 `cursorAuth/accessToken` 与 `cursorAuth/refreshToken` 写为 `cursor-safe-storage:v1:<base64>` 密文，而镜像键 `cursor.accessToken` 仍为明文 JWT。直接读取密文入库会导致后续解析 JWT `sub` 失败（`Unreadable`），本地导入容忍该错误并把密文存盘。
- Fix: `switch/cursor.rs` 识别 `cursor-safe-storage:v1:` 前缀并回退读取 `cursor.accessToken` 明文镜像、忽略加密 `refreshToken`、禁止将密文写回或粘贴入库；`service.rs` 在 `refresh_with` 前从同身份本机 `state.vscdb` 自动自愈已存密文记录；`usage/fetch/cursor.rs` 对密文直接报 `AuthRequired` 并在解析 Ultra `breakdown.bonus` 时采用 `totalPercentUsed`。
- Files: `crates/ss-accounts/src/{switch/cursor.rs,token_import.rs,service.rs,usage/fetch/cursor.rs}`。
- Self-check: `cargo test -p ss-accounts --locked`；任何从 Electron `state.vscdb` 读凭据的适配层，必须检查字段前缀是否为客户端安全存储密文，禁止未经校验直接把字符串当 JWT/token 落库。

## 2026-12-07 - Grok Build 停在登录页，账号卡仍显示「当前」

本机 Grok Build 3.33.23 的访问令牌和缓存邮箱仍在，刷新令牌已缺失。旧版 SkillStar 只要能从镜像读到访问令牌就尝试匹配账号，切换时还会把缺少刷新令牌的记录写成成功。客户端 `isAuthenticated()` 要求两枚令牌都存在。账号页合并对账结果时也会保留旧行的「当前」标记。回归用例见 [Grok Build 本机会话测试](../crates/ss-accounts/src/switch/cursor_tests.rs)，行为约定见[账号切换](./features/accounts/README.md#切号写回)。

## 2026-11-16 - nsh 横向 Flex 行内文本不省略并重叠穿框：默认 flexShrink 为 0

- Symptom: 账号卡配额长标签（如 `Gemini Models · Weekly Limit`）压盖右侧百分比并冲出右列及卡片外框。
- Root cause: `nsh` 采用 React Native 默认 `flexShrink: 0`，`flexDirection: "row"` 下的 `<Text>` 未设 `flexShrink: 1, minWidth: 0` 时保持固有全宽，导致 `numberOfLines: 1` + `textOverflow: "ellipsis"` 不触发。
- Fix: 横向行内可省略 `<Text>` 一律配齐 `flexShrink: 1, minWidth: 0`，右侧数值配 `flexShrink: 0`，卡片与内框加 `overflow: "hidden"`；超长模型组窗口自动退回单列通栏。
- Files: `gui/src/pages/accounts/{logic,meters,card,views}.tsx`。
- Self-check: `nsh test gui`；任何横向行内本应截断却撑破/压盖右侧兄弟节点的 `<Text>`，优先排查是否漏设 `flexShrink: 1, minWidth: 0` 与外框 `overflow: "hidden"`。

## 2026-11-16 - SKILL.md 阅读器在浅色主题下白底白字：排版表是模块级常量，冻结了深色调色板

- Symptom: 切换到「浅白」（`paper`）主题后打开「查看 SKILL.md…」，正文与代码块仍停留深色值（几乎看不见字），而同卡片标题与标签颜色正常切换。
- Root cause: `paletteToken()` 在**模块导入时刻**求值时只会读到启动主题；把颜色存入模块级常量对象后，切主题重跑 JSX 表达式不会让常量对象重新求值。
- Fix: 将样式对象改为渲染期调用的函数（`readerTypography()` / `translationBase()`）并在 JSX 表达式中读取；`setThemeMode()` 同步调用 `setColorScheme()` 更新引擎调色板。
- Files: `gui/src/pages/my_skills/{readerStyle.ts,skillReaderSlot.tsx}`、`gui/src/services/themeMode.ts`。
- Self-check: `nsh test gui`；任意部件切主题不跟随、必须重启才生效时，优先排查是否把 `paletteToken()` 缓存在了模块顶层常量或组件体顶部一次性求值变量中。

## 2026-11-16 - 来源筛选浮层的仓库名单滚轮滚不动：视口框写了高度却没挂 `<Scroll>`

- Symptom: 浮层列表超过视口高度时底部被截断，指针悬停滚轮无响应。
- Root cause: 外框设置了固定高度与 `overflow: "hidden"`，内部却使用裸 `<View>`，内容溢出即被裁切而无滚动容器。
- Fix: 视口框超过阈值时用 `<Scroll style={{ width: "100%", height: "100%" }}>` 包装内容（少于阈值不挂 `<Scroll>`，高度自适应）。
- Files: `gui/src/pages/my_skills/originMenu.tsx`。
- Self-check: `nsh test gui`；注意 `app.texts()` 不做滚动裁切，断言列表可滚动与底项可点击以实际交互为准。

## 2026-11-15 - nsh 顶栏空白拖不动窗口：windowDrag 只沿父链查找，兄弟拖拽层被遮挡

- Symptom: 隐藏原生标题栏后，顶栏留白、侧栏边缘或工具栏控件间隙拖不动窗口。
- Root cause: 平台拾取命中指针下方最内层可响应节点，并只沿 `parent_view()` 向上查找 `windowDrag`；绝对定位兄弟层会被子面板、外框或全宽横幅遮挡。
- Fix: 将 `desktop={{ windowDrag: true }}` 放在顶栏与侧栏的祖先外框上（`Shell` / `Sidebar` / `PageBar` / `AccountsToolbar`）；覆盖层设 `pointerEvents: "box-none"`；工具栏交互控件容器与无 `onPress` 的禁用控件显式标记 `desktop={{ windowDrag: false }}`。
- Files: `gui/src/shell/{Shell,Sidebar,notify}.tsx`、`gui/src/chrome/{toolbar,segmented}.tsx`、`gui/src/pages/{my_skills,marketplace,accounts}/`。
- Self-check: `nsh test gui`；编译运行二进制后实测拖动顶部边距、侧栏顶部与工具栏间隙。

## 2026-11-15 - 内嵌宿主漏传 nsh.json window 配置：顶部多出原生系统标题栏

- Symptom: 启动二进制时顶部出现一条额外系统标题栏，下方侧栏又空出红绿灯预留高度，形成双重占位。
- Root cause: `nsh build` 不把 `window` 配置写进 `gen/bundle.js`；宿主手工构建 `Bundle` 若漏设 `bundle.main_window`，平台后端按默认标题栏建窗。
- Fix: `gui/host/src/lib.rs` 内嵌 `gui/nsh.json`，通过 `MainWindowOptions::from_json` 注入 `bundle.main_window` 与窗口标题。
- Files: `gui/host/src/lib.rs`、`gui/nsh.json`、`gui/src/shell/Sidebar.tsx`。
- Self-check: `cargo test -p ss-gui-host --locked`。

## 2026-11-15 - 内嵌 bundle 过期：启动即报 Could not find export

- Symptom: TSX 与 `gui/native` 导出变更后，`cargo build/run` 仍内嵌旧 `bundle.js`，启动即报导出缺失。
- Root cause: `host/build.rs` 仅在产物缺失时重建，不会因源文件修改触发重新打包。
- Fix: `gui/host/build.rs` 对 `App.tsx`、`nsh.json`、`theme.json`、`src/`、`native/` 逐一注册 `rerun-if-changed` 并比对 mtime，过期即自动执行 `nsh build`。
- Files: `gui/host/build.rs`、`gui/host/src/lib.rs`。
- Self-check: 修改 `gui/src/` 后执行 `cargo check/build --bin skillstar`，确认自动触发重建并更新 `gui/host/gen/bundle.js` mtime。

## 2026-11-15 - `-no_compact_unwind` 让 panic 无法展开，dev/test 的 panic 隔离静默失效

- Symptom: 在 `.cargo/config.toml` 全局配置 `-Wl,-no_compact_unwind` 消除 `__eh_frame section too large` 告警后，测试进程出现 `fatal runtime error: failed to initiate panic, error 5`（`SIGABRT`），`catch_unwind` 与阻塞线程池 panic 恢复静默失效。
- Root cause: ld64 关闭 compact unwind 后，缺少完整 DWARF FDE 的线程栈帧无法完成 `_Unwind_RaiseException` 第一阶段查找。
- Fix: 移除工作区全局链接参数，仅在根包 `build.rs` 用 `cargo:rustc-link-arg-bin=skillstar=-Wl,-no_compact_unwind` 定向作用于产品主二进制；各测试二进制保留正常栈展开。
- Files: `.cargo/config.toml`、`build.rs`、`Cargo.toml`。
- Self-check: 默认参数跑 `cargo test --workspace --locked`；任何测试因 `error 5` 无法 panic 时先检查 `.cargo/config.toml` 是否被加入了全局链接标志。

## 2026-10-15 - 全部取消链接后技能卡仍显示已链接

- Symptom: 批量取消部署后卡片 Agent 图标仍保持高亮，刷新才消失。
- Root cause: `remove_skill_from_all_agents` 删除链接后未主动失效技能列表缓存，刷新读到旧 `agent_links` 快照。
- Fix: 每次删除循环结束后（包含部分成功后失败分支）强制清列表缓存，且按 `targets_canonical_root` 跳过规范根及外来目录。
- Files: `crates/ss-skills/src/deployment/mod.rs`。
- Self-check: `cargo test -p ss-skills --lib --locked remove_skill_from_all_agents_drops_the_skill_list_cache`。

## 2026-10-14 - 易失数据目录把 CLI 凭据软链进 /tmp，清空即悬空

- Symptom: 当开发/演示进程把 `SKILLSTAR_DATA_DIR` 设在 `/tmp` 时，写入或切换的全局文件路径落入易失目录，`/tmp` 清理后外部链接悬空。
- Root cause: 未在写入宿主目录链接前校验数据根是否为持久目录；另外 macOS 下 `/var` 是 `/private/var` 的软链，未规范化路径前缀会导致临时目录判定失配。
- Fix: 提供两侧 `canonicalize` 的 `data_dir_is_volatile()` 校验；数据目录在易失位置且未设置 `SKILLSTAR_TOOL_SYNC_HOME` 测试沙箱时拒绝接管真实 `$HOME` 下的外部状态。
- Files: `crates/ss-core/src/infra/paths.rs`。
- Self-check: `cargo test -p ss-core --locked data_dir_volatility`；所有临时试验和集成测试应优先使用非 `/tmp` 的持久目录或同时隔离 HOME。

## 2026-10-12 - rmcp 3.5.1 让 project-skills MCP 协议测试整进程 SIGABRT

- Symptom: 升级 `rmcp` 到 3.5.x 后，stdio MCP 测试在 `server_capabilities_omit_roots` 触发整进程 `SIGABRT`。
- Root cause: `rmcp` 3.5.x serve 路径在协议测试接管/关闭 stderr 时触发 EIO 导致 panic 无法输出而 abort；降回 `3.4.0` 后稳定通过。
- Fix: 根 `Cargo.toml` 显式锁定 `rmcp = "=3.4.0"`。
- Files: `Cargo.toml`、`Cargo.lock`、`crates/ss-mcp/`。
- Self-check: `cargo test -p ss-mcp --locked -- --test-threads=1`。
- 2026-11-25 复测（为 cargo-deny 的 RUSTSEC-2026-0457/0461/0462 找修复版本）：`rmcp` 3.11.0 上不再中止，但 `cargo test -p ss-mcp --locked` 连跑 5 次都是 46 过 4 败——elicitation 三条加 `server_capabilities_omit_roots`，elicitation 请求被以 `-32600: server-to-client requests are not allowed on protocol 2026-07-28 or later` 拒绝。钉子因此保留；解钉的前提是审批流不再依赖服务端到客户端请求，而不是只改测试。

## 2026-10-09 - Antigravity 镜像目录旧链接未随规范根迁移，持续告警漂移

- Symptom: 存储从 `~/.agents/skills` 迁入 `~/.skillstar/data/skills/installed`（D-100）后，Antigravity 镜像目录下的旧断链被对账判定为「非 SkillStar 所有」并反复打印警告。
- Root cause: 迁移初期只改写了普通 Agent 全局目录，遗漏了镜像目录列表；对账规则又不敢删除无法确认归属的断链。
- Fix: 启动迁移与镜像对账同时覆盖 `global_mirror_dirs`，将明确指向已迁出旧 `~/.agents/skills/<name>` 的断链识别并替换为新规范目标；真实实体目录仍保护不删。
- Files: `crates/ss-skills/src/storage_migration.rs`、`crates/ss-skills/src/deployment/ownership.rs`。
- Self-check: `cargo test -p ss-skills --lib --locked installed_skill_migration_repoints_mirror_links_left_behind`。

## 2026-10-07 - 物化边界防线：符号链接逃逸、名字路径穿越、损坏安装锁与内容 hash 碰撞

- Summary:
  1. 任何技能目录复制必须经过 `materialize::copy_confined`（检测循环、限制文件数/总字节/深度、禁止软链逃逸来源根），禁止裸用跟随链接的递归复制。
  2. 来自 `SKILL.md` frontmatter 的名称拼路径前必须经过 `materialize::canonical_skill_name` 归一化，禁止直接拼接未清洗字段。
  3. 写 `.skill-lock.json` 必须使用先备份再拒绝损坏/过高版本的写守卫（`skill_lock::load_for_write` / `mutate`），不得将看不懂的高版本锁重置为空。
  4. 目录内容校验必须做长度前缀字节流式哈希（`dir_content_hash`），并在判定无标记旧部署前先排除 `.git` 等特征目录，禁止字符串拼接哈希。
  5. 全部临时 `.skillstar-stage-*` / `.skillstar-backup-*` / `.skillstar-retain-*` 由 `sweep_stale_transients` 持锁清扫，仅清理目标仍在的安全残留。
- Files: `crates/ss-skills/src/{materialize,skill_lock}.rs`、`crates/ss-skills/src/deployment/ownership.rs`。
- Self-check: `cargo test -p ss-skills --locked`。

## 2026-10-07 - 根技能永远「可更新」、嵌套路径技能被误报「上游已移除」

- Symptom: 仓库根技能每次检测均报更新可用；嵌套路径（如 `skills/a/b`）误报上游已删除。
- Root cause: GitHub `git/trees/{ref}` 返回的是 commit SHA 而非根 `tree.sha`；旧 API 遍历又把含 `/` 的子路径直接当未找到处理。
- Fix: 检测先将 ref 解析为 commit 再读取 `tree.sha`，嵌套路径逐层遍历子树，只有父 tree 可读且确实缺少目标目录时才判定移除；API 不可达时回退 Git 克隆检查。
- Files: `crates/ss-skills/src/update_check.rs`。
- Self-check: `cargo test -p ss-skills --locked update_check`。

## 2026-10-08 - 账号与额度刷新常见陷阱：毫秒时间戳、客户端私有字段被覆盖与缺设备标识

- Symptom: 接入或刷新多平台凭证时，发生有效期算成五万年永不触发刷新、切号写回抹除客户端扩展 JSON/protobuf 未知字段、或计费接口返回缺少 `X-Device-Mid` 错误。
- Fix & Rules:
  1. 第三方凭据时间戳必须核实秒/毫秒单位（如 Claude Code `expiresAt` 为毫秒），将单位编码进字段名（`expires_at_ms`）并保留单一换算函数（`/ 1_000`）。
  2. 额度刷新若令牌无变化禁止写回客户端文件；写回前比对客户端最新会话并原位保留未知扩展字段；非沙箱环境仅按 [D-072](./decisions.md#d-072密钥纯本地加密-json-存储为主仅对官方硬要求目标定点豁免钥匙串) / [D-114](./decisions.md#d-114antigravity-切号在-macos-写入系统钥匙串) 豁免项操作钥匙串。
- Files: `crates/ss-accounts/`。
- Self-check: `cargo test -p ss-accounts --locked`。

## 2026-09-02 - 测试继承 hook 的 GIT_DIR 污染真实仓库 & 普通目录向上逃逸

- Symptom: Git hook 中运行测试导致宿主仓库 `.git/config` 被改写；对非 Git 技能目录跑更新检测时 `git` 向上查找到 `$HOME` 或父级仓库。
- Fix: 所有外部命令（含测试夹具）统一经过 `command_with_path` 剥离 `GIT_DIR` / `GIT_WORK_TREE` / `GIT_INDEX_FILE` / `GIT_COMMON_DIR` 等环境变量；`check_update_in_session` 在操作前显式检查目标目录自身存在 `.git`。
- Files: `crates/ss-core/src/infra/path_env.rs`、`crates/ss-git/src/ops.rs`。
- Self-check: `GIT_DIR=/.git GIT_WORK_TREE=. cargo test -p ss-core --lib path_env`、`cargo test -p ss-git --locked`。

## 2026-09-01 - 跨 host 复用 ETag 造成假 304 & SOCKS5 本地 DNS 污染

- Symptom: 切换 GitHub/Marketplace 镜像后返回假 304 导致内容卡旧；启用 `socks5://` 代理时仍受本机 DNS 污染失败。
- Fix: `If-None-Match` 严格绑定签发该 ETag 的 `source_host`；SOCKS5 代理统一规范为 `socks5h://` 远端解析 DNS；匿名镜像连通性探测使用公开 raw URL GET 而非根路径 HEAD。见 [D-023](./decisions.md#d-023拉取多源化与网络加固镜像用户排序回退socks5h-与-etag-绑-host)。
- Files: `crates/ss-core/src/config/{github_mirror,proxy}.rs`、`crates/ss-marketplace/src/remote/`。
- Self-check: `cargo test -p ss-core --locked --lib -- github_mirror proxy`、`cargo test -p ss-marketplace --locked`。

## 2026-08-31 - 跨平台 Git / 进程行为差异（Windows 路径与 CRLF、Linux 进程组取消）

- Summary:
  1. Windows `GIT_CONFIG_GLOBAL` 中 `[url "..."] insteadOf` 不能保留未转义反斜杠，必须经 `local_file_url` 转成 `file:///C:/...`；测试初始化仓库必须钉死 `core.autocrlf=false` 与 `core.eol=lf`，避免将内容校验 digest 算成 CRLF 版本；Windows 环境变量大小写不敏感，校验覆盖须在子进程环境（如 `cmd /C set`）观测。
  2. Linux 终止超时子进程仅当确认 child 自身为进程组长（`process_group(0)`）时才向负 PID 发送信号，防止误杀整条 CI job 进程组。
- Files: `crates/ss-git/src/ops.rs`、`crates/ss-git/src/transport.rs`。
- Self-check: `cargo test -p ss-git --locked --lib`。

## 2026-08-12 - Marketplace degraded 快照自锁、URL 拼接与同步状态一致原则

- Summary:
  1. 拼接 host 与 path 时必须在 `join_url` 两端防御斜杠（`trim_end_matches('/')` + `trim_start_matches('/')`），防止拼成非法域名。
  2. 新鲜度判据（`sync_state` scope）必须与写入 scope 一致，不得用「表内已有行」代替 `last_success_at` 或 `degraded_reason`；降级载荷不得写入完整 TTL，同时在收到非 304 完整载荷时无条件解除 `degraded_reason`（degraded 时不发 ETag）。
  3. 数据库/网络排障速查：
     ```bash
     sqlite3 ~/.skillstar/cache/marketplace/marketplace.db \
       "SELECT scope,last_success_at,last_error,next_refresh_at,degraded_reason,source_host,etag FROM marketplace_sync_state;"
     ```
- Files: `crates/ss-marketplace/src/remote/`、`crates/ss-marketplace/src/snapshot/`。
- Self-check: `cargo test -p ss-marketplace --locked`。

## 2026-08-05 - 稀疏工作树代表性错误与 SKILL.md 符号链接读取边界

- Symptom: 使用部分检出工作树预览私有/大型仓库时漏掉其它路径文件，或恶意仓库利用符号链接诱导发现器读取工作树外文件。
- Fix: 完整仓库扫描清单由 `git ls-tree` 权威产出；发现器对遍历目录树与 `SKILL.md` 本身使用 `symlink_metadata` 拒绝外部符号链接，并强制单文件大小上限（1 MiB）。
- Files: `crates/ss-skills/src/discovery/`。
- Self-check: `cargo test -p ss-skills --locked`。
