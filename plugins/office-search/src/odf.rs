use super::Emit;
use anyhow::{ensure, Context, Result};
use roxmltree::{Document, Node};

const TEXT: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";
const TABLE: &str = "urn:oasis:names:tc:opendocument:xmlns:table:1.0";
const DRAW: &str = "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0";
const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";

fn paragraph(node: Node) -> bool {
    node.has_tag_name((TEXT, "p")) || node.has_tag_name((TEXT, "h"))
}

fn append_text(n: Node, value: &mut String) -> Result<()> {
    if n.is_text() {
        value.push_str(n.text().unwrap_or_default());
    } else if n.has_tag_name((TEXT, "tab")) {
        value.push('\t');
    } else if n.has_tag_name((TEXT, "line-break")) {
        value.push('\n');
    } else if n.has_tag_name((TEXT, "s")) {
        let spaces: usize = n.attribute((TEXT, "c")).unwrap_or("1").parse()?;
        ensure!(spaces <= 1_000_000, "文档空格数超限");
        value.extend(std::iter::repeat_n(' ', spaces));
    } else if n.tag_name().namespace() == Some(TEXT) || n.has_tag_name((DRAW, "a")) {
        for child in n.children() {
            append_text(child, value)?;
        }
    }
    ensure!(value.len() <= 8 << 20, "文档行超过 8 MiB");
    Ok(())
}

fn paragraphs(root: Node, prefix: &str, emit: &mut Emit<'_>) -> Result<()> {
    let mut count = 0;
    for p in root.descendants().filter(|n| paragraph(*n)) {
        if p.ancestors().any(|n| {
            n.has_tag_name((OFFICE, "annotation"))
                || n.has_tag_name((TEXT, "tracked-changes"))
                || n.tag_name().name() == "notes"
        }) {
            continue;
        }
        count += 1;
        let mut value = String::new();
        append_text(p, &mut value)?;
        for (i, line) in value.split('\n').enumerate() {
            let mut location = format!("{prefix}第 {count} 段");
            if i > 0 {
                location.push_str(&format!(" · 第 {} 行", i + 1));
            }
            emit(&location, line)?;
        }
    }
    Ok(())
}

fn sheet_rows(sheet: Node, emit: &mut Emit<'_>) -> Result<()> {
    let name = sheet.attribute((TABLE, "name")).unwrap_or("");
    let mut number = 1u64;
    for row in sheet
        .descendants()
        .filter(|n| n.has_tag_name((TABLE, "table-row")))
    {
        let repeat: u64 = row
            .attribute((TABLE, "number-rows-repeated"))
            .unwrap_or("1")
            .parse()?;
        let next = number.checked_add(repeat).context("工作表行号溢出")?;
        let mut fields = Vec::new();
        let mut column = 0usize;
        let mut bytes = 0;
        for cell in row.children().filter(|n| {
            n.has_tag_name((TABLE, "table-cell")) || n.has_tag_name((TABLE, "covered-table-cell"))
        }) {
            let width: usize = cell
                .attribute((TABLE, "number-columns-repeated"))
                .unwrap_or("1")
                .parse()?;
            let end = column.checked_add(width).context("工作表列号溢出")?;
            ensure!(end <= 16384, "工作表列数超限");
            let mut value = String::new();
            for p in cell.children().filter(|n| paragraph(*n)) {
                if !value.is_empty() {
                    value.push(' ');
                }
                append_text(p, &mut value)?;
            }
            if !value.is_empty() {
                bytes += value.len().saturating_mul(width);
                ensure!(bytes <= 8 << 20, "工作表行过长");
                fields.resize(column, String::new());
                fields.resize(end, value.replace('\n', " "));
            }
            column = end;
        }
        if !fields.is_empty() {
            let value = fields.join("\t");
            ensure!(next <= 1_048_577, "工作表行数超限");
            for r in number..next {
                emit(&format!("{name} · 第 {r} 行"), &value)?;
            }
        }
        number = next;
    }
    Ok(())
}

pub fn extract(xml: &str, format: &str, emit: &mut Emit<'_>) -> Result<()> {
    let doc = Document::parse(xml)?;
    let body = doc
        .descendants()
        .find(|n| n.has_tag_name((OFFICE, "body")))
        .context("缺少文档正文")?;
    match format {
        "ods" => {
            for sheet in body
                .descendants()
                .filter(|n| n.has_tag_name((TABLE, "table")))
            {
                sheet_rows(sheet, emit)?;
            }
        }
        "odp" => {
            for (i, page) in body
                .descendants()
                .filter(|n| n.has_tag_name((DRAW, "page")))
                .enumerate()
            {
                paragraphs(page, &format!("第 {} 张幻灯片 · ", i + 1), emit)?;
            }
        }
        _ => paragraphs(body, "", emit)?,
    }
    Ok(())
}
