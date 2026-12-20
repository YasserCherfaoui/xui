use crate::provider::{MediaAttachment, MediaKind};
use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Returns true if the character belongs to an Arabic Unicode block.
pub fn is_arabic_char(c: char) -> bool {
    matches!(
        c as u32,
        0x0600..=0x06FF // Arabic
            | 0x0750..=0x077F // Arabic Supplement
            | 0x0870..=0x089F // Arabic Extended-B
            | 0x08A0..=0x08FF // Arabic Extended-A
            | 0xFB50..=0xFDFF // Arabic Presentation Forms-A
            | 0xFE70..=0xFEFF // Arabic Presentation Forms-B
    )
}

/// Returns true if the text contains any Arabic characters.
pub fn contains_arabic(text: &str) -> bool {
    text.chars().any(is_arabic_char)
}

/// Reorders a single line using Unicode BiDi (UAX #9) when `enable_bidi` is true
/// and the line contains right-to-left characters.
pub fn format_display_line(line: &str, enable_bidi: bool) -> String {
    if !enable_bidi || !contains_arabic(line) {
        return line.to_string();
    }
    let bidi_info = BidiInfo::new(line, None);
    let mut out = String::with_capacity(line.len());
    for (idx, para) in bidi_info.paragraphs.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let line_range = para.range.clone();
        out.push_str(&bidi_info.reorder_line(para, line_range));
    }
    out
}

/// Formats multi-line text with optional BiDi reordering per paragraph.
pub fn format_display_text(text: &str, enable_bidi: bool) -> String {
    if !enable_bidi || !contains_arabic(text) {
        return text.to_string();
    }
    text.lines()
        .map(|l| format_display_line(l, true))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Truncates text to at most `max_cols` terminal display columns without splitting
/// multi-codepoint emoji sequences (ZWJ, skin tones, flags) or Arabic combining marks.
pub fn truncate_to_display_width(text: &str, max_cols: usize) -> String {
    if max_cols == 0 {
        return String::new();
    }
    let normalized = text.replace('\n', " ");
    let mut used = 0usize;
    let mut out = String::new();
    let mut truncated = false;

    for g in normalized.graphemes(true) {
        let gw = g.width();
        if used + gw > max_cols {
            truncated = true;
            break;
        }
        out.push_str(g);
        used += gw;
    }

    if truncated && max_cols >= 1 {
        while out.width() + 1 > max_cols && !out.is_empty() {
            if let Some((idx, _)) = out.grapheme_indices(true).last() {
                out.truncate(idx);
            } else {
                break;
            }
        }
        out.push('…');
    }

    out
}

/// Formats a video duration in milliseconds as `m:ss`.
pub fn format_duration(duration_ms: u64) -> String {
    let total_secs = duration_ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

/// Returns a compact emoji summary badge for a post's media attachments, e.g. `[📷2 🎬1]`.
pub fn media_summary_badge(media: &[MediaAttachment]) -> Option<String> {
    if media.is_empty() {
        return None;
    }
    let mut photos = 0usize;
    let mut videos = 0usize;
    let mut gifs = 0usize;
    let mut other = 0usize;
    for m in media {
        match m.kind {
            MediaKind::Photo => photos += 1,
            MediaKind::Video => videos += 1,
            MediaKind::AnimatedGif => gifs += 1,
            MediaKind::Unknown => other += 1,
        }
    }
    let mut parts = Vec::new();
    if photos > 0 {
        parts.push(if photos > 1 {
            format!("📷{photos}")
        } else {
            "📷".to_string()
        });
    }
    if videos > 0 {
        parts.push(if videos > 1 {
            format!("🎬{videos}")
        } else {
            "🎬".to_string()
        });
    }
    if gifs > 0 {
        parts.push(if gifs > 1 {
            format!("🎞{gifs}")
        } else {
            "🎞".to_string()
        });
    }
    if other > 0 {
        parts.push(if other > 1 {
            format!("📎{other}")
        } else {
            "📎".to_string()
        });
    }
    Some(format!("[{}]", parts.join(" ")))
}

/// Returns a human-readable label for a single media attachment.
pub fn media_item_label(m: &MediaAttachment) -> String {
    let mut label = match m.kind {
        MediaKind::Photo => "📷 Photo".to_string(),
        MediaKind::Video => match m.duration_ms {
            Some(ms) => format!("🎬 Video ({})", format_duration(ms)),
            None => "🎬 Video".to_string(),
        },
        MediaKind::AnimatedGif => "🎞 GIF".to_string(),
        MediaKind::Unknown => "📎 Media".to_string(),
    };
    if let (Some(w), Some(h)) = (m.width, m.height) {
        label.push_str(&format!(" {w}×{h}"));
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_arabic_text() {
        assert!(contains_arabic("مرحبا بالعالم"));
        assert!(contains_arabic("Hello مرحبا"));
        assert!(!contains_arabic("Hello world 🚀"));
    }

    #[test]
    fn bidi_leaves_ltr_unchanged_and_reorders_arabic() {
        let ltr = "Rust & xui 🚀";
        assert_eq!(format_display_line(ltr, true), ltr);

        let ar = "مرحبا بالعالم";
        let reordered = format_display_line(ar, true);
        assert_ne!(reordered, ar);
        assert_eq!(format_display_line(ar, false), ar);
    }

    #[test]
    fn truncates_on_grapheme_boundaries_without_splitting_emoji() {
        let text = "Hello 👨‍👩‍👧‍👦 world";
        let short = truncate_to_display_width(text, 9);
        assert!(short.ends_with('…'));
        // Ensure every grapheme in the truncated output is intact (no stray ZWJ)
        assert!(!short.contains('\u{200D}') || short.contains("👨‍👩‍👧‍👦"));
    }

    #[test]
    fn formats_media_badges_and_duration() {
        assert_eq!(format_duration(75_000), "1:15");
        let media = vec![
            MediaAttachment {
                media_key: "1".into(),
                kind: MediaKind::Photo,
                url: Some("https://example.com/1.jpg".into()),
                preview_image_url: None,
                alt_text: None,
                width: Some(1280),
                height: Some(720),
                duration_ms: None,
            },
            MediaAttachment {
                media_key: "2".into(),
                kind: MediaKind::Photo,
                url: Some("https://example.com/2.jpg".into()),
                preview_image_url: None,
                alt_text: None,
                width: None,
                height: None,
                duration_ms: None,
            },
            MediaAttachment {
                media_key: "3".into(),
                kind: MediaKind::Video,
                url: None,
                preview_image_url: Some("https://example.com/thumb.jpg".into()),
                alt_text: None,
                width: None,
                height: None,
                duration_ms: Some(15_000),
            },
        ];
        assert_eq!(media_summary_badge(&media).as_deref(), Some("[📷2 🎬]"));
        assert_eq!(media_item_label(&media[0]), "📷 Photo 1280×720");
        assert_eq!(media_item_label(&media[2]), "🎬 Video (0:15)");
    }
}
