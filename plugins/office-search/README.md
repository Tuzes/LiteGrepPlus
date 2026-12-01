# 文档搜索插件

默认发行版在桌面和 CLI 中启用此插件。选择文件、目录或包含这些文件的归档即可搜索。多关键词、正则和高亮沿用普通文本的设置。

| 文件 | 一条结果的正文 | 双击后的定位 |
| --- | --- | --- |
| Word（.doc、.docx） | 正文或表格中的段落，手动换行分开显示 | 第几段、段内行 |
| Excel（.xls、.xlsx） | 同一工作表行的显示值，按列用制表符分隔，保留中间空列 | 工作表名、实际行号 |
| PowerPoint（.ppt、.pptx） | 幻灯片内文本框或表格里的段落 | 幻灯片序号、段落 |
| PDF（.pdf） | 从文本层按版面顺序提取的行 | 页码、该页提取文本的行号 |

右栏显示分页加载的文本上下文，命中行有底色，命中词沿用原高亮。返回结果会恢复滚动位置。Word 自动折行取决于字体和窗口宽度，定位使用正文段落。PDF 多栏、特殊字体的阅读顺序和字符质量取决于原文件的文本层。图片保持为图片；纯扫描 PDF 没有可搜索正文。对已有文字层的扫描件可搜索该层。

## 安装与验证

Office 搜索需要 LibreOffice Writer、Calc、Impress。PDF 搜索需要 Poppler 的 `pdftotext`。Linux 的 DEB 将这四个组件声明为推荐依赖。如果系统关闭了推荐依赖安装，可执行以下命令。

```sh
sudo apt install libreoffice-writer libreoffice-calc libreoffice-impress poppler-utils
litegrep -e 预算 -- ./年度报表.xlsx
```

插件默认从 PATH 启动 `soffice` 和 `pdftotext`，也可分别用 `LITEGREP_SOFFICE`、`LITEGREP_PDFTOTEXT` 指定可执行文件绝对路径。Windows PowerShell 示例（将 Poppler 路径替换为实际安装位置）：

```powershell
$env:LITEGREP_SOFFICE = "$env:ProgramFiles\LibreOffice\program\soffice.com"
$env:LITEGREP_PDFTOTEXT = "C:\Tools\poppler\Library\bin\pdftotext.exe"
cargo run -p litegrep-cli -- -e 预算 -- .\年度报表.xlsx
cargo run -p litegrep-desktop
```

macOS 的 LibreOffice 可执行文件通常在 `/Applications/LibreOffice.app/Contents/MacOS/soffice`。从图形启动器打开应用时，工具路径需要在该进程的环境中可见。缺少某个工具、转换超时或文件读取失败时，搜索会报告具体文件和诊断，其他可读取的来源继续搜索。

## 架构与扩展

- 公共接口位于 `crates/litegrep-plugin-api/src/lib.rs`。实现 `DocumentPlugin` 的读取器声明支持的扩展名，并按阅读顺序回调 `emit(location, text)`。位置用于显示，只有正文参与匹配。
- 插件代码全部在本目录。Office 由独立的无界面 LibreOffice 进程转换到临时 ODF，解析器只打开包中的 `content.xml`。PDF 由 Poppler 提取 UTF-8 文本，以分页符恢复页码。没有 OCR 阶段。
- 宿主在 `crates/litegrep-core/src/plugins.rs` 选择已启用的读取器，在 `documents.rs` 建立文本索引，在普通 ZIP 分类之前按文件名分派。归档成员使用其虚拟文件名。匹配结果和文档上下文在作业私有的 SQLite 索引中一并提交，预览按范围查询。源文档发生变化后，用户需重新搜索。
- 每次转换使用独立临时目录和 LibreOffice 配置。最多同时处理两个文档，单次外部转换限时 120 秒。解析正文限 64 MiB，每文档的索引输入限 256 MiB 和 200 万条。取消搜索会停止转换，作业释放时删除预览索引。
- Office 搜索插件内置于默认构建，可在设置中启停。新增独立进程读取器可直接从[插件管理](../README.md)添加。构建精简 CLI 可执行 `cargo build -p litegrep-cli --release --no-default-features`。桌面端对应命令为 `cargo build -p litegrep-desktop --release --no-default-features --features custom-protocol`。

## 开源实现调研

| 项目 | 能力及本次取舍 |
| --- | --- |
| [LibreOffice](https://help.libreoffice.org/latest/en-US/text/shared/guide/start_parameters.html) | 官方支持无界面转换、指定输出目录和独立用户配置。本插件用它统一读取新旧 Office 格式，再从 ODF 恢复段落、工作表行和幻灯片。|
| [Poppler](https://poppler.freedesktop.org/) | 提供 PDF 处理库与工具。本插件使用其命令行文本提取工具，生成带分页边界的文本预览。|
| [Apache POI](https://poi.apache.org/text-extraction.html) | 提供新旧 Word、Excel、PowerPoint 的文本提取接口，可作为另一个读取器的实现路线，需要 Java 运行环境。|
| [PDF.js](https://mozilla.github.io/pdf.js/) | 开源浏览器 PDF 解析和页面渲染器，适合需要保留页面外观的预览。当前右栏按行显示文本，复用已有的虚拟列表。|

## 复测

从仓库根目录执行。文档用例需要 Python 3、Pillow 和上述两种转换工具，桌面用例另需 Linux WebKitWebDriver 和可用的显示环境或 Xvfb。

```sh
cargo test --workspace --locked
cargo build --workspace --release --locked --features litegrep-desktop/custom-protocol
python3 plugins/office-search/qa/verify.py --desktop
```

脚本生成七种格式，核对 CLI 正文及定位、归档成员、图片零命中、缺失依赖和损坏文件，再在实际 WebView 中双击四类文档并检查高亮与预览位置。Linux 实测输出见 [验收记录](qa/linux-verification.json)。
