# NUTS 候选投递与退回补充

## 安装或升级 CLI 与 Skill

1. 安装包含候选反馈功能的 NUTBOOK 并完整退出旧实例，再启动一次新版本。应用启动时部署同安装版本的 CLI。macOS 正式版默认使用 `~/Library/Application Support/com.hayley.nutbook/cli/nutbook`。Windows 或自定义数据目录可从 NUTS 的「复制定时领取指令」读出绝对 CLI 路径和 `NUTBOOK_APP_DATA_DIR`。开发版用下面的隔离预览路径。
2. 使用配套源码中的 [nuts Skill](../../integrations/nuts/SKILL.md)。新装时，将其放进 Agent 扫描的 Skill 目录下的 `nuts/SKILL.md`。例如，这台 macOS 上 Codex 使用 `~/.agents/skills/nuts/SKILL.md`。升级时先备份当前文件，然后与新版对照。若有本地定制，将定制合并到新版后再替换，保留现有目录里的其他文件。macOS 可用 `cp "$HOME/.agents/skills/nuts/SKILL.md" "$(mktemp /tmp/nuts-skill-backup.XXXXXX)"` 备份，再用 `diff -u "$HOME/.agents/skills/nuts/SKILL.md" integrations/nuts/SKILL.md` 对照。重新开启 Agent 对话，确认它能看到「Scheduled research and candidate delivery」和「Completing candidate feedback」两节。
3. 对实际会被 Agent 调用的绝对路径运行 `nutbook --help`，确认列出 `nuts intake`、`nuts candidates`、`nuts claim-candidate` 和 `nuts submit-candidate`。设置目标安装的 `NUTBOOK_APP_DATA_DIR` 后，运行 `nuts boards --json` 和 `nuts board-config <board-id> --json`，确认白板名称、ID 和规则与桌面一致。版本号相同的 CLI 也可能来自旧构建，以命令列表为准。
4. 若旧 CLI 仍缺少命令，先检查新应用是否完整退出重开，以及当前 Agent 指向的是正式、开发还是自定义数据目录。若应用启动日志明确显示拒绝替换已有 CLI，先核对该文件的所有权和来源。已确认可移走时，退出应用并将旧 CLI 改名备份，再让应用重新部署。保留资料库及 Skill 自定义内容。

## 让 Agent 定时检索并投递

在可访问这台电脑及对应资料库的 Agent 环境里设定日程。指明频率、时区、检索范围、时段和白板，例如「北京时间每个工作日 9:00 检索过去 24 小时内的教育内容创作选题，按这张白板的规则筛选，核对出处后投递。没有合格候选时跳过投递。」将明确的 CLI 路径、数据目录、白板 ID 一并交给 Agent。每次投递生成一条收件箱回执。超时或结果不明确时，从同一运行目录用原 JSON 重试。

Agent 若同时处理候选反馈，可在单独的运行中调用 `nuts claim-candidate <board-id> --json`。用户也可以在退回候选后复制该候选的领取指令，交给 Agent 立即处理。NUTBOOK 内置的议题调度继续从已开放的议题领取任务。

## macOS 隔离验收

在仓库根目录、使用项目要求的 Node 22 运行以下命令。保留同一个终端，以便后续命令沿用隔离数据目录。

```sh
npm run build:frontend
cargo build --manifest-path src-tauri/Cargo.toml --bins
preview="$(mktemp -d /private/tmp/nutbook-candidate-preview.XXXXXX)"
export NUTBOOK_APP_DATA_DIR="$preview"
cli="$PWD/src-tauri/target/debug/nutbook-cli-bin"
"$cli" nuts create-board "微博候选验收" article --json
```

把上一步返回的 `id` 填入下面的 `board`。两次投递应返回同一个回执 ID，且每次都只有两条候选。

```sh
board='<上一步白板 ID>'
"$cli" nuts board-config "$board" --json
"$cli" nuts intake "$board" tests/fixtures/nuts/weibo-candidate-feedback.json --json
"$cli" nuts intake "$board" tests/fixtures/nuts/weibo-candidate-feedback.json --json
"$PWD/src-tauri/target/debug/NUTBOOK" &
```

1. 在 NUTS 切到「微博候选验收」，从白板底部「收件箱」打开「微博候选补充验收（虚构样本）」。将「社区图书交换」放上白板。
2. 在「通勤噪声」点「退回补充」。先输入文字按 Esc，确认焦点回到按钮。再填「请说明三条记录来自哪里、缺少哪些证据，并把结论收窄到样本能支持的观察问题」，点「发送反馈」。候选显示待补充，另一条仍可在白板查看。
3. 使用「复制候选领取指令」让装有新 Skill 的本机 Agent 领取并补交。也可用仓库里的 [修订样本](../../tests/fixtures/nuts/weibo-candidate-revision.json) 演练。沿用同一终端的环境，先执行 `"$cli" nuts claim-candidate "$board" --json`，再使用返回的候选 ID 与凭证执行 `"$cli" nuts submit-candidate "$board" '<candidate_id>' '<token>' tests/fixtures/nuts/weibo-candidate-revision.json --json`。
4. 回执应自动显示新版。关闭回执或退出隔离应用，再使用同一数据目录重开。核对当前版本上方的修订意见，点「查看原稿」核对原版本，在新版上点「创建议题」，确认标题和素材使用新版。新议题保持草稿，另一条仍关联原来的白板卡片。样本是虚构材料，适合本地检查。
