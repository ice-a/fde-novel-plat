# 墨案 InkCase

[项目介绍与工作台预览](https://ice-a.github.io/fde-novel-plat/) · [快速开始](#快速开始) · [架构说明](docs/design.md)

墨案是一款本地 AI 小说写作工具。你可以从一句设想写出开篇，选中一段让模型润色，或加载自己的 `SKILL.md`。正文支持 Markdown 编辑、分栏预览和本地自动保存。

## 快速开始

### Windows x64 开发预览版 v0.1.0

[下载安装包](https://github.com/ice-a/fde-novel-plat/releases/download/v0.1.0/InkCase-0.1.0-windows-x64-setup.exe) · [下载免安装版](https://github.com/ice-a/fde-novel-plat/releases/download/v0.1.0/InkCase-0.1.0-windows-x64.exe) · [版本说明与 SHA-256 校验值](https://github.com/ice-a/fde-novel-plat/releases/tag/v0.1.0)

两种版本任选其一。免安装版可直接运行，需要 Microsoft Edge WebView2 运行时。安装包会在缺少该运行时时联网安装。程序未做代码签名。桌面版无需 Node.js 或 pnpm，写作和预览可离线使用。AI 功能需另外启动本机模型服务。

### 从源码运行网页版

安装 Node.js 22.18 或更高版本和 pnpm，在项目根目录运行以下命令。

```sh
pnpm install --frozen-lockfile
pnpm dev
```

打开 [本地工作台](http://127.0.0.1:7320/)。如果已有静态预览在这个地址运行，可以直接使用。

1. 点击左上角书名，选择「新建作品」。首次打开会看到示例作品《长夜将尽》。手机上先点击左上角的侧栏按钮。
2. 点击「章节目录」旁的加号新建章节。直接修改顶部的标题，按 Enter 进入正文。搜索框匹配当前作品的标题和正文。
3. 切换「编辑」「分栏」「预览」查看效果。选中文字可以使用格式工具栏。问号按钮显示常用 Markdown 语法。
4. 停止输入后自动保存。按 `Ctrl+S` 或 `⌘S` 可立即保存。关闭页面前，确认右下角显示「已保存到本地」。

## AI 写作

默认打开「AI 写作」。选择续写、润色、改写、扩写、大纲或审稿，填写写作要求，点击「开始生成」或在要求框内按 `Ctrl+Enter`。新建空白章后，可以直接输入故事设想。生成过程中可点击「停止生成」。

- 选中正文时，模型收到选段、书名、章名、所选技能和写作要求。没有选段时使用当前章全文。勾选「参考上章结尾」会额外发送上一章末尾最多 1000 个 UTF-16 代码单元。
- 候选稿在右侧实时显示。可以复制、舍弃、追加到章末或替换原选段。没有选段时，替换已有整章需要确认。写入后可立即撤销。候选稿在刷新后会丢失。
- 若切换章节或正文发生变化，候选稿会禁用写入操作，以免覆盖新内容。

### 启动本地模型

工作台默认访问 `http://127.0.0.1:7331/v1`。在已安装 LM Studio 的 llama.cpp 运行时和一个 GGUF 语言模型的 Windows 电脑上，从项目根目录另开一个 PowerShell 窗口运行以下脚本。脚本只在本机监听，空闲 10 分钟后释放模型资源。保留窗口，使用 `Ctrl+C` 停止服务。

```powershell
.\scripts\local-model.ps1
```

有多个模型或运行时安装在其他位置时，可用 `-Model` 和 `-Server` 分别指定 GGUF 文件和 `llama-server.exe` 的路径。脚本使用本机已验证的 llama.cpp 参数，其他版本可能需要调整。可用 `-GpuLayers 0` 切换至 CPU 推理。

也可以点击面板顶部的模型名称，填写已有本地服务的端口，点击「重新连接」并选择模型。服务需提供 `GET /v1/models`、`POST /v1/chat/completions`，并允许相应客户端的跨域请求。Windows 桌面版的来源为 `http://tauri.localhost`，本地开发网页的来源为 `http://127.0.0.1:7320`。工作台只接受本机端口，不保存 API 密钥。若自行连接代理服务，请检查其数据去向。

### 加载写作技能

点击「加载 Skill」，选择一个或多个 UTF-8 编码的 `.md` 文件。可直接使用 [对话潜台词示例](docs/skills/dialogue/SKILL.md)。技能支持 `---` 分隔的 `name` 和 `description` 字段，正文作为模型指令。普通 Markdown 文件也可以导入，标题或文件名作为技能名称。点击技能说明查看完整指令或移除自定义技能。

技能保存在当前浏览器的本地存储中，书架备份不包含技能，请保留原文件。加载器只使用所选文件中的文字，不执行脚本，也不会自动访问技能目录下的其他文件。

## 导入、导出与恢复

| 操作 | 结果 |
| --- | --- |
| 导入 UTF-8 编码的 `.md`、`.markdown` 或 `.txt` | 每个文件追加为当前作品的一章，文件名用作标题 |
| 导出当前章节 | 保存原始 Markdown 正文，标题用作文件名 |
| 导出整本作品 | 在 Markdown 文件中按顺序写入书名、章节标题和正文 |
| 备份书架 | 将所有作品、章节和选中位置保存到 JSON 文件 |
| 导入一份 JSON 备份 | 在书架中追加副本，保留原有作品。重复导入会产生多个副本 |

**本地保存范围** 书架保存在当前浏览器、当前地址的 IndexedDB 中。`localhost` 和 `127.0.0.1`、不同端口、不同浏览器和桌面应用使用独立的存储。请固定使用同一地址。清理站点数据、使用临时浏览窗口或更换设备可能导致稿件不可用，请定期导出书架备份。导出的文件为明文。

如果另一个窗口先保存了新版本，当前窗口会提示冲突并停止覆盖。先点击「备份书架」保存当前窗口的内容，再刷新并导入该备份，核对两份作品。

## 旧版数据

旧数据库保留在 `apps/publisher/data/`，应用不会自动读取该目录。已有 `inkcase-local.json` 时，点击工作台右上角的「导入」并选择该文件即可。

需要自行转换旧库时，在项目根目录运行 `python scripts/migrate.py`。脚本只读打开 `inkcase.db`，导出书名、章节标题、Markdown 正文和旧草稿。旧草稿单独放入「旧版草稿」，可能与正文重复。已有同名备份时脚本会停止，避免覆盖。旧库及备份已加入 Git 忽略规则。

## Markdown 预览

支持标题、粗体、斜体、删除线、引用、分隔线、有序和无序列表、任务列表、表格、行内代码与代码块。为避免打开稿件时访问外部资源，图片只显示说明，链接显示文字，原始 HTML 按文本处理。导出保留原始 Markdown 标记。字符数统计包含标点与 Markdown 标记，忽略空白字符。

## 开发与构建

```sh
pnpm typecheck
pnpm test
pnpm build
```

在 Windows x64 上安装 Rust MSVC 工具链、Visual Studio C++ 构建工具、WebView2 和 Tauri CLI 2 后，可在项目根目录构建桌面版。

```powershell
pnpm install --frozen-lockfile
cd apps/desktop
cargo tauri build --bundles nsis -- --locked
```

可执行文件位于 `src-tauri/target/release/inkcase-desktop.exe`，安装包位于同一目录下的 `bundle/nsis/`。

静态产物位于 `apps/desktop/dist`。安装了 Python 时可在项目根目录运行以下命令预览构建结果。请先停止占用同一端口的开发服务器。

```sh
python -m http.server 7320 --directory apps/desktop/dist --bind 127.0.0.1
```

[项目介绍页](https://ice-a.github.io/fde-novel-plat/) 使用独立的示例数据。有关存储和渲染的实现，见[架构说明](docs/design.md)。
