# NUTS 候选投递与退回补充

## 安装或升级 CLI 与 Skill

1. 安装包含候选反馈功能的 NUTBOOK 并完整退出旧实例，再启动一次新版本。应用启动时部署同安装版本的 CLI。macOS 正式版默认使用 `~/Library/Application Support/com.hayley.nutbook/cli/nutbook`。Windows 或自定义数据目录可从 NUTS 的「复制定时领取指令」读出绝对 CLI 路径和 `NUTBOOK_APP_DATA_DIR`。开发版用下面的隔离预览路径。
2. 使用配套源码中的 [nuts Skill](../../integrations/nuts/SKILL.md)。新装时，将其放进 Agent 扫描的 Skill 目录下的 `nuts/SKILL.md`。例如，这台 macOS 上 Codex 使用 `~/.agents/skills/nuts/SKILL.md`。升级时先备份当前文件，然后与新版对照。若有本地定制，将定制合并到新版后再替换，保留现有目录里的其他文件。macOS 可用 `cp "$HOME/.agents/skills/nuts/SKILL.md" "$(mktemp /tmp/nuts-skill-backup.XXXXXX)"` 备份，再用 `diff -u "$HOME/.agents/skills/nuts/SKILL.md" integrations/nuts/SKILL.md` 对照。重新开启 Agent 对话，确认它能看到「Scheduled research and candidate delivery」和「Completing candidate feedback」两节。
3. 对实际会被 Agent 调用的绝对路径运行 `nutbook --help`，确认列出 `nuts intake`、`nuts candidates`、`nuts claim-candidate` 和 `nuts submit-candidate`。设置目标安装的 `NUTBOOK_APP_DATA_DIR` 后，运行 `nuts boards --json` 和 `nuts board-config <board-id> --json`，确认白板名称、ID 和规则与桌面一致。版本号相同的 CLI 也可能来自旧构建，以命令列表为准。
4. 若旧 CLI 仍缺少命令，先检查新应用是否完整退出重开，以及当前 Agent 指向的是正式、开发还是自定义数据目录。若应用启动日志明确显示拒绝替换已有 CLI，先核对该文件的所有权和来源。已确认可移走时，退出应用并将旧 CLI 改名备份，再让应用重新部署。保留资料库及 Skill 自定义内容。

## 白板整理与 Agent 值守

右键点击议题标题，选择「整理卡片」即可紧凑排列该议题内的卡片。程序根据卡片尺寸决定排布宽度，保留图片大小，遇到放不下宽图的空位会优先放入能容纳的小卡片。整理后可在提示中点击「撤销」。

要整理整张白板，打开「Agent 值守」中的「自动整理白板」，点击「立即整理」或设置周期。议题只会整体移动，内部排版保持原样。程序整理时，相邻的散卡会临时视为一堆，堆内对齐，堆间留出更大的间隔。相邻关系可以通过中间的卡片连接。要让两堆保持独立，请在边缘之间留出超过 48 个白板像素的间隔。整理不会创建议题或改变归属。

选择 Agent 后，立即整理和定时整理都会向所选服务提供卡片标题、摘要、位置与尺寸、分堆编号和是否属于议题。macOS 会用系统 Vision 在本机识别散卡图片，最多发送每张图的前 480 个识别字符，不发送原图。图片中可能包含私人文字，若只想在本机排版，请用「程序整理」。

Agent 会参考手动分堆。笔记、截图和新闻链接明确指向同一件事时，可以跨堆放在一起。仅有宽泛的关键词重合时保留分堆。未识别出文字的图片不能被跨堆抽取。拖动卡片后，下次整理会按新位置判断。

「立即整理」尽量保留当前阅读位置，缩放低于 75% 时会恢复到 75%。定时整理保持当前缩放。想查看全貌时可手动使用白板的「适应内容」按钮。

白板推荐和外部检索可以分别选择 Agent 和周期。白板推荐根据散卡的标题和摘要提出议题。外部检索按填写的主题和来源查找公开资料，也可以复制任务提示词，直接与 Agent 商定定时任务。已在聊天中安排的任务无需在这里重复开启。

两类推荐都会进入白板底部的收件箱。有新进展时，收起的底栏会显示红点。打开虚线标出的提案，查看讨论目标和将归入议题的素材。点击「确认建立议题」后，白板上才会出现独立草稿。

「自动派发议题」与「全部议题」共用设置。选好 Agent 并打开开关后，已有和之后开放的议题都会交给该 Agent。尚未开放的草稿不会派发。

## 从 Markdown 创建 HTML 作品

在资料库打开 Markdown，通过「更多 → 导出中心 → HTML → 在 NUTS 中定制」选择白板、填写目标，点击「创建 HTML 议题」。打开转换窗口前会先处理未保存的编辑。创建时会核对磁盘内容并复制正文。原文件发生变化时，重新打开后再试。取消不会创建议题。

默认要求保留措辞、顺序和段落。需要改写时，在目标中明确说明范围。进入新议题后可以补充截图、链接、文件和资料库引用，再开放议题并派给 Agent。创建草稿不会自动派发。原文保留是给 Agent 的要求，交稿后仍应核对内容。

在已有议题点击「衍生议题」。Markdown 议题默认衍生 HTML，HTML 议题默认衍生 Markdown，也可以选择与原议题相同的输出格式。沿用议题素材会复制素材卡片和图片用途，保留资料库引用。选择已有版本时只取该版正文，图片需另行添加。HTML 只提取静态文字，不运行脚本，也不复制交互。每次创建都会生成独立草稿，分别管理版本、标注和成果。需要在原稿上继续改时，直接在审阅栏提交修订。

## 预览和优化 Markdown 排版

在导出中心双击模板，或选中模板后点击右上角的眼睛图标。点击预览右上角的返回箭头可以重新选择模板。调整右侧选项后预览会更新。阅读 HTML 和长图显示首屏，演示 HTML 可以翻页，PDF 显示 A4 首页。打开「封面和目录」可以查看 PDF 封面。预览不运行作品脚本或加载远程图片。PDF 的实际分页和页码以打印结果为准。

演示 HTML 和 PDF 可以开启「AI 优化排版与分页」。下拉列表显示已连接的 Agent，并记住上次选择。点击「优化并导出 HTML」或「优化并导出 PDF」才会发送正文和排版信息。校验通过后自动打开保存窗口。取消保存后可以直接用已优化的排版再次导出，无需重复调用 Agent。优化或校验失败时不会导出，可重试或关闭 AI 直接导出。Agent 可以建议增加分页、收紧或放宽正文行距和段间距，保留模板和原文，不创建议题。演示稿会重新渲染并检查内容覆盖和溢出。关闭开关可取消或恢复原排版。更换模板、格式或排版设置会清除本次建议。

普通导出默认关闭 AI，可继续离线使用。PDF 和长图沿用现有导出引擎。

## 从议题交付 HTML

1. 在白板选中素材创建议题，或从候选创建议题。在「交付格式」选择 HTML。白板初始默认值为 Markdown。可在「白板工作规则」中设置新议题默认交付格式，创建时可单独更改。已有议题及其各版仍沿用原格式。

   在目标中直接说明用途，例如「根据文章介绍模型，视觉参考截图，交互参考链接」。在议题详情页点 ＋ 从资料库选择文章，也可以拖入本地文件，或在输入框外粘贴截图、单条网页链接。新增素材在下次领取时生效。HTML 领取结果附带 [创作 Skill](../../integrations/nuts-html/SKILL.md)，按目标和明确指定的图片用途处理参考，无法打开链接时应说明限制。

   粘贴网页链接后，NUTS 在后台读取公开网页的标题、摘要和封面。点卡片右下角的「···」可以改标题、写说明。清空自填内容后恢复网页信息。右键「刷新预览」会保留手写内容。双击卡片仍打开原网址。个人说明会随下一次领取交给 Agent。

   白板右上角的「链接布局」按钮在小图、大图和纯文字之间循环切换，每块白板分别记忆。右键单张卡片选择「卡片布局」可以固定其样式，选「跟随白板」即可恢复。切换时卡片位置不变，白板中央短暂显示当前布局。

   初稿与修订都须满足离线交付、资源路径和权限要求。在此范围内，优先执行本次目标、明确的素材用途和修订意见，其次遵循白板规则及适用的白板 Skill。内置 HTML 创作建议只补充未指定的设计细节。例如，导入的设计 Skill 要求首屏只放标题时，保留标题页。若本次目标明确要求首屏展示图表，就按该 Skill 的视觉风格展示图表。
2. 开放议题后派给 Agent。使用外部 CLI 时，领取结果中的 `task.output_format` 为 `html`。使用配套的 [nuts Skill](../../integrations/nuts/SKILL.md) 提交完整 UTF-8 HTML 文档，大小上限为 2 MiB。SVG 内联，CSS 和普通 JavaScript 可以内联，也可拆到同目录的 `assets/`。普通图片用 `<img src="assets/mark.png">`。支持 PNG、JPEG、GIF 和 WebP，单张上限 10 MiB，每版合计上限 24 MiB。
3. 如需离线验收，可以用 [课堂报告样本](../../tests/fixtures/nuts/html-report/draft.html) 和同目录的 `assets/` 作为首稿。用领取该议题的 CLI、数据目录和令牌执行 `nutbook nuts submit <issue-id> <token> <draft.html> --json`。
4. 在议题中打开稿件，右侧自动展开 HTML 标注栏。标注时，鼠标移到元素上会显示边框。点条形图，输入意见并点「保存标注」。点暂停图标后可操作页面，检查图片、切换占比、翻到下一页再返回。点右栏底部的「提交并开放修订」，回到原议题派发或等待领取。
5. 点击右上角「更多 → 另存文件」，选择目标文件夹，可另存当前版本的 HTML 和引用的样式、脚本及本地图片（同目录 `assets/`），不改变议题状态。
6. 修订领取结果在 `previous.markdown` 提供所选版本的完整 HTML，`extra` 包含意见和元素定位。交回完整新版，保留引用但没有重新提供的资源从所选底稿继承。回到议题可打开各版或选择「存为成果」。重启后从资料库打开成果，核对图片和交互。

### 多文件离线项目

打开[近邻投票实验](../../tests/fixtures/nuts/html-project/draft.html)，切换 K 值。可将样本文件夹移到任意目录，断网后重新打开入口核对图标、配色和票数。只提交 HTML 入口，NUTBOOK 按引用收集文件，忽略目录里的无关内容。

- 用 `<link rel="stylesheet" href="assets/lesson.css">` 加载样式，使用 `<script src="assets/vote.js"></script>` 加载脚本。样式表中的 `url("mark.png")` 相对于样式表，内联样式则使用 `url("assets/mark.png")`。
- 资源放在单层 `assets/` 中。CSS 和 JS 使用 UTF-8，合计不超过 2 MiB，计入每版 24 MiB 资源总量。不要引用远程资源、绝对路径、上级目录、符号链接或其他项目的文件。请直接引用每个样式表，使用普通脚本，避免模块、动态加载和网络请求。程序无法静态核对脚本运行时拼出的地址。
- 修订时从 `previous.markdown` 读入口，从 `previous_files` 读所选底稿的样式与脚本。建议每次在新目录交稿，仅放入口和改过的资源。比如仅将 `vote.js` 的最后一次调用改为 `render(5)`，保留入口引用，就能沿用底稿样式和图标。去掉资源引用后，新版本不再收录该资源。另存草稿使用版本快照，另存已保存成果以当前磁盘文件为准。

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
