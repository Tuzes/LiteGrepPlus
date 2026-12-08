use anyhow::{Context, Result};
use encoding_rs::{DecoderResult, GBK, UTF_16BE, UTF_16LE, UTF_8};
use std::{
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    ops::Range,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Gbk,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text(Encoding, usize),
    Zip,
    Gzip,
    Rar,
    Tar,
    Skip(&'static str),
}

pub fn classify_source(sample: &[u8]) -> Kind {
    if sample.is_empty() {
        return Kind::Skip("空文件");
    }
    if sample.starts_with(b"Rar!\x1a\x07") {
        return Kind::Rar;
    }
    if sample.starts_with(b"PK\x03\x04") || sample.starts_with(b"PK\x05\x06") {
        return Kind::Zip;
    }
    if sample.starts_with(&[0x1f, 0x8b]) {
        return Kind::Gzip;
    }
    if sample.get(257..262) == Some(b"ustar") {
        return Kind::Tar;
    }
    if sample.starts_with(b"\x89PNG")
        || sample.starts_with(b"GIF8")
        || sample.starts_with(&[255, 216, 255])
        || sample.starts_with(b"%PDF-")
    {
        return Kind::Skip("非文本格式");
    }
    for (bom, enc) in [
        (&[255, 254][..], Encoding::Utf16Le),
        (&[254, 255], Encoding::Utf16Be),
        (&[239, 187, 191], Encoding::Utf8),
    ] {
        if sample.starts_with(bom) {
            return Kind::Text(enc, bom.len());
        }
    }
    if sample.iter().any(|b| matches!(*b,0..=8|14..=31|127)) {
        return Kind::Skip("二进制文件");
    }
    match std::str::from_utf8(sample) {
        Ok(_) => Kind::Text(Encoding::Utf8, 0),
        Err(err) if err.error_len().is_none() => Kind::Text(Encoding::Utf8, 0),
        Err(_) => {
            // The sample can end in the middle of a legacy two-byte character.
            let mut decoder = GBK.new_decoder_without_bom_handling();
            let mut output = String::with_capacity(sample.len() * 3);
            let (result, _) =
                decoder.decode_to_string_without_replacement(sample, &mut output, false);
            if !matches!(result, DecoderResult::Malformed(..)) {
                return Kind::Text(Encoding::Gbk, 0);
            }
            // A sample with a few malformed bytes can still be a UTF-8 log.
            let invalid: usize = sample
                .utf8_chunks()
                .map(|chunk| chunk.invalid().len())
                .sum();
            if sample.len() >= 4 && invalid <= (sample.len() / 32).max(1) {
                Kind::Text(Encoding::Utf8, 0)
            } else {
                Kind::Skip("二进制文件")
            }
        }
    }
}

pub fn inspect(reader: &mut (impl Read + Seek)) -> Result<Kind> {
    let mut sample = Vec::new();
    reader.by_ref().take(8192).read_to_end(&mut sample)?;
    reader.seek(SeekFrom::Start(0))?;
    Ok(classify_source(&sample))
}

pub struct LogicalLine {
    pub line_no: u64,
    pub offset: u64,
    pub text: String,
    pub malformed: Vec<Range<usize>>,
}
pub struct LineCheckpoint {
    pub line_no: u64,
    pub offset: u64,
}

fn push_replacement(text: &mut String) -> Range<usize> {
    let start = text.len();
    text.push('\u{fffd}');
    start..text.len()
}

fn decode_line(bytes: &[u8], encoding: Encoding) -> Result<(String, Vec<Range<usize>>)> {
    if encoding == Encoding::Utf8 {
        if let Ok(text) = std::str::from_utf8(bytes) {
            return Ok((text.to_owned(), Vec::new()));
        }
    }
    let codec = match encoding {
        Encoding::Utf8 => UTF_8,
        Encoding::Utf16Le => UTF_16LE,
        Encoding::Utf16Be => UTF_16BE,
        Encoding::Gbk => GBK,
    };
    let mut decoder = codec.new_decoder_without_bom_handling();
    let mut remaining = bytes;
    let mut text = String::new();
    let mut malformed = Vec::new();
    loop {
        let capacity = decoder
            .max_utf8_buffer_length_without_replacement(remaining.len())
            .context("文本行过长")?;
        text.reserve(capacity);
        let (result, read) =
            decoder.decode_to_string_without_replacement(remaining, &mut text, true);
        remaining = &remaining[read..];
        match result {
            DecoderResult::InputEmpty => return Ok((text, malformed)),
            DecoderResult::Malformed(..) => {
                malformed.push(push_replacement(&mut text));
            }
            DecoderResult::OutputFull => unreachable!("已预留解码输出空间"),
        }
    }
}

fn replace_nuls(text: &mut String, malformed: &mut Vec<Range<usize>>) {
    for (index, _) in text.match_indices('\0') {
        if let Some(last) = malformed.last_mut().filter(|range| range.end == index) {
            last.end += 1;
        } else {
            malformed.push(index..index + 1);
        }
    }
    malformed.sort_unstable_by_key(|range| range.start);
    let mut clean = String::with_capacity(text.len());
    let mut start = 0;
    for range in malformed {
        clean.push_str(&text[start..range.start]);
        start = range.end;
        *range = push_replacement(&mut clean);
    }
    clean.push_str(&text[start..]);
    *text = clean;
}

pub fn decode_lines<R: BufRead>(
    mut reader: R,
    encoding: Encoding,
    mut line_no: u64,
    mut offset: u64,
    mut visit: impl FnMut(LogicalLine) -> Result<bool>,
) -> Result<()> {
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let wide = matches!(encoding, Encoding::Utf16Be | Encoding::Utf16Le);
        if wide {
            // Decode aligned code units so LF bytes in other characters cannot split a line.
            let mut unit = [0u8; 2];
            loop {
                let read = reader.read(&mut unit)?;
                if read == 0 {
                    break;
                }
                if read == 1 && reader.read(&mut unit[1..])? == 0 {
                    bytes.push(unit[0]);
                    break;
                }
                bytes.extend_from_slice(&unit);
                if unit
                    == if encoding == Encoding::Utf16Be {
                        [0, 10]
                    } else {
                        [10, 0]
                    }
                {
                    break;
                }
            }
        } else {
            reader.read_until(b'\n', &mut bytes)?;
        }
        if bytes.is_empty() {
            break;
        }
        let (mut text, mut malformed) = decode_line(&bytes, encoding)?;
        if text.ends_with('\n') {
            text.pop();
            if text.ends_with('\r') {
                text.pop();
            }
        }
        if text.contains('\0') {
            replace_nuls(&mut text, &mut malformed);
        }
        let n = bytes.len() as u64;
        if !visit(LogicalLine {
            line_no,
            offset,
            text,
            malformed,
        })? {
            break;
        }
        offset += n;
        line_no += 1;
    }
    Ok(())
}
pub fn read_from(
    path: &std::path::Path,
    enc: Encoding,
    at: LineCheckpoint,
    visit: impl FnMut(LogicalLine) -> Result<bool>,
) -> Result<()> {
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(at.offset))?;
    decode_lines(BufReader::new(file), enc, at.line_no, at.offset, visit)
}
