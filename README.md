# LiteGrep+

LiteGrep+ 是本地文本搜索器。桌面窗口沿用原型的关键词树、设置和分文件结果，命令行与桌面共用 Rust 搜索引擎。两个入口可直接读取目录、文件、ZIP、RAR、GZ 和嵌套归档。

可从 GitHub Releases 下载 Windows x64 和 Linux x64 的安装包、命令行压缩包和校验和文件。自行构建的发行物位于 `dist/windows-x64/` 或 `dist/linux-x64/`。在 Linux 安装 `LiteGrepPlus.deb` 后，可以从应用菜单打开 LiteGrep+，也可以运行 `litegrep-desktop`。单独的 CLI 可在终端直接执行。[更新说明](CHANGELOG.md)

```bash
litegrep -e ERROR -e WARN -e timeout -- ./logs
litegrep -E 'ERR.*R|WARN' -- ./backup.zip
litegrep --config litegrepplus-settings.json -- ./logs
```

在「设置 → 插件管理」中可启停或添加本地读取器，详见[本地插件清单与接口](plugins/README.md)。在预览右上角选择「用默认应用打开」可交给系统关联程序。

默认启用文档搜索插件，支持 Word、Excel、PowerPoint 和带文本层的 PDF。双击文档结果可查看命中段落、工作表行、幻灯片段落或 PDF 页内行。依赖配置和开源方案调研见[文档搜索插件](plugins/office-search/README.md)。

CLI 每个匹配行输出一次，文本文件格式为 `来源:行号:原文`，文档格式为 `来源:文档位置:原文`。退出码 0 表示命中，1 表示无命中，2 表示参数或读取错误，130 表示中断。发生部分读取错误时，已完成来源的结果仍会输出。

文本中无法解码的字节显示为「�」，其余文本继续参与匹配。常规文本搜索和正则匹配都会跳过这些位置。

桌面中可直接输入路径或将多个来源拖入左栏。含分号的手输路径用双引号括起，输入框的内容会在下次启动时恢复。双击匹配行可在右栏查看源文件，再用“返回匹配结果”恢复位置。在设置中可以调整缓存、线程和显示选项，导入或导出关键词树与设置。

首次打开时，关键词与匹配结果为空。使用左栏的「新增关键词」或「新增分组」开始配置，每行右侧的铅笔和垃圾桶按钮分别用于改名和删除。删除分组会同时删除其中的关键词和子分组。两栏并排时，可拖动中间的分割线调整宽度。

首次打开桌面应用会显示八步使用指引，逐步介绍搜索范围、关键词、结果预览、设置和布局调整。完成或跳过后，可从「设置 → 使用帮助 → 重新查看使用指引」再次打开。

## 从源码运行

需要 Rust stable、C/C++ 编译器和 CMake。Windows 构建也支持使用 Visual Studio 自带的 CMake。Linux 桌面还需要 GTK 3、WebKitGTK 4.1 的开发包和 Tauri 的系统依赖。libarchive 源码随仓库提供，编译时静态链接到程序。

```bash
cargo build -p litegrep-cli --release --locked
cargo run -p litegrep-desktop --locked
cargo test -p litegrep-core -p litegrep-cli --locked
```

也可以从仓库根目录启动带界面的 Tauri 开发窗口。首次运行先安装 `qa` 中的 Node.js 依赖：

```bash
npm ci --prefix qa
npm run tauri dev
```

## 验收

原型验收使用 Node.js、Playwright 和 Chromium。Linux 原生桌面自动化使用 WebKitWebDriver、Xvfb、xdotool、xclip 以及系统 Python 的 GTK 3 绑定。可以用 `WEBKIT_DRIVER` 指定驱动路径。

```bash
npm ci --prefix qa
node qa/node_modules/playwright/cli.js install chromium
python3 qa/run.py --run rc1 --task all
python3 qa/release/verify.py --run rc1 --platform linux-x64
```

`qa/package.py` 在本机生成对应平台的安装包和 CLI。运行上面的验收命令后，可在本地 `artifacts/qa/rc1/final/` 查看生成的报告，任务与证据要求见 [实施计划](docs/跨平台文本搜索器实施计划.md)。

## Windows 本机验证

在装有 Rust MSVC 工具链、Visual Studio C++ 构建工具、CMake、Node.js、Python 3 及 WebView2 Runtime 的 Windows x64 机器上，用 PowerShell 从仓库根目录运行：

```powershell
$env:PYTHON = "python"
cargo test -p litegrep-core -p litegrep-cli --locked
cargo run -p litegrep-desktop --locked
```

关闭测试窗口后，用以下命令构建 MSI 和独立命令行程序：

```powershell
npm ci --prefix qa
python qa/package.py --run rc1
.\dist\windows-x64\litegrep.exe -e ERROR -e WARN -e timeout -- .\src-tauri\resources\demo
```

预期打印 10 行。安装 `dist/windows-x64/LiteGrepPlus.msi` 后，按 [安装版桌面验收步骤](qa/desktop/native-smoke.md) 检查原生拖放、缩放、源文件定位和设置。
