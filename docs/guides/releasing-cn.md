# 发布流程

[返回 README](../../README-CN.md) · [English](./releasing.md)

提交 PR 或推送 release tag 前，请先切换到 Node 22（安装 `.nvmrc` 指定版本后执行
`nvm use`），并且每次 clone 后先执行一次：

```bash
npm run setup-hooks
```

本地 pre-push 会拒绝受追踪文件有未提交改动的工作区，并检查实际推送范围的空白错误。
`npm run check:push` 使用 Node 22 和已安装的依赖，为前端改动执行构建和检查，语言文件
有变化时加跑 i18n。需要完整的本地质量检查时，显式运行 `npm run check:ci`。

PR CI 会按改动范围选择任务。纯文档检查差异，独立前端组件执行前端构建和对应浏览器测试。
共享入口、原生代码、依赖、打包、CI 或无法归类的改动跑完整跨平台检查。每次都由
`Cross-platform Gate` 汇总。手动运行 **CI** 会跑全量。

发布构建改为手动触发，创建 tag 不会自动消耗打包分钟。PR 合并后，先从目标 `main`
提交运行 **Release preflight**：它会在原生 Windows 上验证 `beforeBuild` 的 CLI 资源，
并在原生 macOS 上做 release 编译。通过后才创建一个指向该确切提交、不可变的 `vX.Y.Z`
tag，再以该 tag 手动运行 **Build desktop app**。构建会拒绝没有同一提交预检的 tag，复用
依赖与编译中间物缓存，打包前清理缓存的安装包，并由唯一最终节点写入 Release。请在仓库
设置中保护 `v*` tag，禁止 force update。

## macOS 签名更新

将 Tauri 签名工具生成的完整 `.pub` 内容填入仓库 Actions 变量 `NUTBOOK_UPDATE_PUBLIC_KEY`。对应私钥保存在 Actions secret `NUTBOOK_UPDATE_PRIVATE_KEY`，密码保存在 `NUTBOOK_UPDATE_PRIVATE_KEY_PASSWORD`，并保留加密离线备份。后续版本沿用同一密钥，已安装的应用才能验证更新。macOS 编译步骤内置公钥，只有打包步骤接收私钥。

两套 `.app.tar.gz` 与 `.sig` 随三个安装包及其 SHA-256 文件一起交付。构建流程核验全部十个文件后上传草稿，再重新下载并核验两种架构、签名及文件字节。独立的手动发布流程会再次下载并核验。 [Tauri 更新签名文档](https://v2.tauri.app/plugin/updater/#signing)

首次通过 DMG 安装内置公钥的版本。此后可通过 **偏好设定 → 检查更新** 下载，验证通过后选择 **重启并更新**。更新会在原安装目录替换应用。首次安装或安装目录无法写入时可使用 DMG。macOS 应用包继续使用 ad-hoc 签名。

## Release 说明固定格式

GitHub Release 页面标题使用 `NUTBOOK X.Y.Z — English Feature / 中文功能`。写本版主功能或主要改动，英文在前，中文在后，版本号后使用长破折号 `—`，两种语言之间使用 ` / `。例如 `NUTBOOK 1.5.2 — HTML Export Center / HTML 导出中心`。

生产安装包仅携带锁定的 Playwright 驱动（约 13 MB 未压缩）、描述文件、检查/安装脚本和 worker；不得下载或打包 Node、Chromium。系统 Node.js 22 / 24 和浏览器优先复用，缺少浏览器时仅通过用户明确执行的命令安装到默认共享缓存。自动测试的浏览器准备与生产打包分开。核验最终资源包含 publishing-runtime 的驱动及脚本，不得有 wechat-runtime、Node 或浏览器树，并报告实际包体增量。

沿用 1.3.0 的双语导航结构，不直接把自动生成的变更列表作为最终正文。

1. 首行使用 `# NUTBOOK X.Y.Z`，紧接 `[中文](#user-content-zh) | [English](#user-content-en)`。
2. 中文先行：独立的 `<a id="zh"></a>`、`## 中文`、`### 新增功能`、`### 安装说明`。
3. 用 `---` 分隔；英文部分使用 `<a id="en"></a>`、`## English`、`### What's new`、`### Installation`。
4. 两种语言分别包含功能变化、三平台安装包名称、SHA-256 校验与首次安装说明、上一版本到当前版本的完整变更链接。
5. 保留历史版本导航的 `user-content-` 前缀。正式发布前回读远端草稿，核对页面标题（`gh release view <tag> --json name` 中的 `name`）、导航与锚点、章节顺序、版本号、附件名和链接。
6. 无协议变更时，不在发布说明中额外强调协议；不得凭模板更改现有声明。格式和安装包校验完成前保持草稿；上传成功不等于正式发布。
