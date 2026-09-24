// src/filters/bbcode.rs

use std::collections::HashMap;
use tera::{Filter, Value, to_value, try_get_value};
use bbx::{
    BBParser,
    Token,
    html::{
        HtmlSerializer,
        HtmlTagWriter,
        HtmlTokenWriter,
        SimpleHtmlWriter,
        builtins::all_core_v1_tags
    }
};

struct ColorTag;

impl HtmlTagWriter for ColorTag {
    fn match_tag(&self, tag: &str) -> bool {
        tag == "color"
    }

    fn open_tag(&self, _w: &dyn HtmlTokenWriter, token: &Token<'_, ()>, out: &mut String) {
        let color = token.args().unwrap_or("inherit");
        // Sanitize: only allow alphanumeric, #, and basic punctuation to
        // prevent style injection like "red; background: url(...)"
        let safe_color: String = color
            .chars()
            .filter(|&c| c.is_alphanumeric() || matches!(c, '#' | '-' | '(' | ')' | ',' | '.' | '%'))
            .collect();
        out.push_str(&format!("<span style=\"color: {safe_color}\">"));
    }

    fn close_tag(&self, _w: &dyn HtmlTokenWriter, _open: &Token<'_, ()>, _close: &Token<'_, ()>, out: &mut String) {
        out.push_str("</span>");
    }

    fn standalone_tag(&self, _w: &dyn HtmlTokenWriter, _token: &Token<'_, ()>, _out: &mut String) {
        // [color] is never standalone
    }
}

struct SizeTag;

impl HtmlTagWriter for SizeTag {
    fn match_tag(&self, tag: &str) -> bool {
        tag == "size"
    }

    fn open_tag(&self, _w: &dyn HtmlTokenWriter, token: &Token<'_, ()>, out: &mut String) {
        // Only allow plain integers to be safe
        let size = token.args().unwrap_or("16");
        let safe_size: String = size
            .chars()
            .filter(|&c| c.is_ascii_digit())
            .collect();
        let safe_size = if safe_size.is_empty() { "16".to_string() } else { safe_size };
        out.push_str(&format!("<span style=\"font-size: {safe_size}px\">"));
    }

    fn close_tag(&self, _w: &dyn HtmlTokenWriter, _open: &Token<'_, ()>, _close: &Token<'_, ()>, out: &mut String) {
        out.push_str("</span>");
    }

    fn standalone_tag(&self, _w: &dyn HtmlTokenWriter, _token: &Token<'_, ()>, _out: &mut String) {}
}

struct UrlTag;

impl HtmlTagWriter for UrlTag {
    fn match_tag(&self, tag: &str) -> bool {
        tag == "url"
    }

    fn open_tag(&self, _w: &dyn HtmlTokenWriter, token: &Token<'_, ()>, out: &mut String) {
        let href = token.args().unwrap_or("#");
        let href = href.strip_prefix('=')
            .unwrap_or(href)          // if no '=', keep original
            .trim();
        // Only allow http/https to prevent javascript: URLs etc.
        let safe_href = if href.starts_with("http://") || href.starts_with("https://") {
            href
        } else {
            "#"
        };

        out.push_str(&format!("<a href=\"{safe_href}\" rel=\"nofollow noopener\">"));
    }

    fn close_tag(&self, _w: &dyn HtmlTokenWriter, _open: &Token<'_, ()>, _close: &Token<'_, ()>, out: &mut String) {
        out.push_str("</a>");
    }

    fn standalone_tag(&self, _w: &dyn HtmlTokenWriter, _token: &Token<'_, ()>, _out: &mut String) {}
}

struct StrikeTag;

impl HtmlTagWriter for StrikeTag {
    fn match_tag(&self, tag: &str) -> bool {
        tag == "s"
    }

    fn open_tag(&self, _w: &dyn HtmlTokenWriter, token: &Token<'_, ()>, out: &mut String) {
        out.push_str(&format!("<s>"));
    }

    fn close_tag(&self, _w: &dyn HtmlTokenWriter, _open: &Token<'_, ()>, _close: &Token<'_, ()>, out: &mut String) {
        out.push_str("</s>");
    }

    fn standalone_tag(&self, _w: &dyn HtmlTokenWriter, _token: &Token<'_, ()>, _out: &mut String) {}
}

struct SpoilerTag;

impl HtmlTagWriter for SpoilerTag {
    fn match_tag(&self, tag: &str) -> bool {
        tag == "spoiler"
    }

    fn open_tag(&self, _w: &dyn HtmlTokenWriter, token: &Token<'_, ()>, out: &mut String) {
        out.push_str(&format!("<span class='spoiler'>"));
    }

    fn close_tag(&self, _w: &dyn HtmlTokenWriter, _open: &Token<'_, ()>, _close: &Token<'_, ()>, out: &mut String) {
        out.push_str("</span>");
    }

    fn standalone_tag(&self, _w: &dyn HtmlTokenWriter, _token: &Token<'_, ()>, _out: &mut String) {}
}

struct ImgTag;

impl HtmlTagWriter for ImgTag {
    fn match_tag(&self, tag: &str) -> bool {
        tag == "img"
    }

    fn open_tag(&self, _w: &dyn HtmlTokenWriter, token: &Token<'_, ()>, out: &mut String) {
        let src = token.args().unwrap_or("#");
        let src = src.strip_prefix('=')
            .unwrap_or(src)          // if no '=', keep original
            .trim();
        // Only allow http/https to prevent javascript: URLs etc.
        let safe_src = if src.starts_with("http://") || src.starts_with("https://") {
            src
        } else {
            "#"
        };

        out.push_str(&format!("<img src=\"{safe_src}\" alt=\""));
    }

    fn close_tag(&self, _w: &dyn HtmlTokenWriter, _open: &Token<'_, ()>, _close: &Token<'_, ()>, out: &mut String) {
        out.push_str("\">");
    }

    fn standalone_tag(&self, _w: &dyn HtmlTokenWriter, _token: &Token<'_, ()>, _out: &mut String) {}
}

pub struct BbcodeFilter;

impl Filter for BbcodeFilter {
    fn filter(&self, value: &Value, _args: &HashMap<String, Value>) -> tera::Result<Value> {
        let input = try_get_value!("bbcode", "value", String, value);

        let mut tags = all_core_v1_tags();
        tags.push(Box::new(ColorTag));
        tags.push(Box::new(SizeTag));
        tags.push(Box::new(UrlTag));
        tags.push(Box::new(ImgTag));
        tags.push(Box::new(StrikeTag));
        tags.push(Box::new(SpoilerTag));

        let mut serializer: HtmlSerializer<SimpleHtmlWriter> =
            HtmlSerializer::with_tags(tags);
        let parser = BBParser::new(&input);
        let html = serializer.serialize(parser);
        to_value(html).map_err(|e| tera::Error::msg(e.to_string()))
    }
}