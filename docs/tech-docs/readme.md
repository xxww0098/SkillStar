# SkillStar 技术文档

`docs/tech-docs/` 存放 SkillStar 的技术文档。本文件是技术文档的入口，也是本目录的文档引用树。

> 维护规则：技术文档的新增、删除、修改、查询（增删改查）都要同步维护本文件，保证引用树与实际文档一致。

## 文档引用树

- [OAuth 登录凭证保活：SkillStar 现状审计与 cockpit-tools 对照](./oauth-credential-keepalive.md) — OAuth 登录后的 token 续期现状、过期根因、cockpit-tools TokenKeeper 拆解与 D-141/D-142 两轮实施记录
- [nsh 移植手册：从 GPUI Kit 到 Native Shell（TSX + Rust `nshm`）](./nsh-porting-guide.md) — `gui/nsh`（TSX UI DSL 薄宿主 `ss-gui-nsh`）与 `gui/nsh/ext/skillstar-native`（Rust `nshm` 扩展 `ss-gui-nshm`）的开发参考（D-145 已于 2026-12-23 升级至 TSX + `nshm` 范式，并保留 D-144 原生层经验）
