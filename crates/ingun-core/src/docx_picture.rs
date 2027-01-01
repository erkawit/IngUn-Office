//! Writes picture edits back into a paragraph's original XML.
//!
//! The editor numbers a paragraph's pictures in order (`data-img`), the way the reader
//! met them: every `a:blip` / `v:imagedata` that points at an image, outside an
//! `mc:Fallback`. A picture the user moved, resized or rewrapped is patched in place, so
//! the rest of Word's markup (crop, effects, alt text, the fallback copy) is kept:
//!
//! * DrawingML (`wp:anchor`): `wp:posOffset` moves by the difference from where the
//!   picture was when opened, `wp:extent` and the picture's `a:ext` scale with the new
//!   size, `behindDoc` follows the layer, and the wrap element is replaced;
//! * VML (`v:shape` with `v:imagedata`): `margin-left`, `margin-top`, `width`, `height`
//!   and `z-index` in its `style`;
//! * `remove`: the run holding the picture is dropped (the editor writes it anew, for
//!   example when it now sits in line with the text).

use crate::models::KeanImageEdit;

const EMU_PER_PX: f64 = 9525.0;
const PT_PER_PX: f64 = 0.75;

/// Byte ranges of `<mc:Fallback>...</mc:Fallback>` blocks.
fn fallback_ranges(xml: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = xml[from..].find("<mc:Fallback") {
        let s = from + i;
        let e = xml[s..].find("</mc:Fallback>").map(|j| s + j + "</mc:Fallback>".len()).unwrap_or(xml.len());
        out.push((s, e));
        from = e;
    }
    out
}

/// Pictures in order: (position of the reference, is VML).
fn pictures(xml: &str) -> Vec<(usize, bool)> {
    let fb = fallback_ranges(xml);
    let inside = |p: usize| fb.iter().any(|(s, e)| p >= *s && p < *e);
    let mut out = Vec::new();
    for (tag, vml) in [("<a:blip ", false), ("<v:imagedata ", true)] {
        let mut from = 0;
        while let Some(i) = xml[from..].find(tag) {
            let p = from + i;
            from = p + tag.len();
            let end = xml[p..].find('>').map(|j| p + j).unwrap_or(xml.len());
            let t = &xml[p..end];
            let has_ref = t.contains("r:embed=") || t.contains("r:id=");
            if has_ref && !inside(p) {
                out.push((p, vml));
            }
        }
    }
    out.sort();
    out
}

/// The element `<name ...>...</name>` that encloses `pos`: (start, end).
fn enclosing(xml: &str, pos: usize, name: &str) -> Option<(usize, usize)> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut s = xml[..pos].rfind(&open)?;
    // Skip `<w:rPr` when looking for `<w:r`: the next character must end the name.
    while !matches!(xml.as_bytes().get(s + open.len()), Some(b' ') | Some(b'>') | Some(b'/')) {
        s = xml[..s].rfind(&open)?;
    }
    let e = xml[pos..].find(&close).map(|j| pos + j + close.len())?;
    Some((s, e))
}

fn attr(tag: &str, name: &str) -> Option<(usize, usize)> {
    let pat = format!(" {name}=\"");
    let i = tag.find(&pat)? + pat.len();
    let j = tag[i..].find('"')? + i;
    Some((i, j))
}

fn set_attr(tag: &str, name: &str, value: &str) -> String {
    match attr(tag, name) {
        Some((i, j)) => format!("{}{}{}", &tag[..i], value, &tag[j..]),
        None => {
            let cut = if tag.ends_with("/>") { tag.len() - 2 } else { tag.len() - 1 };
            format!("{} {}=\"{}\"{}", &tag[..cut], name, value, &tag[cut..])
        }
    }
}

fn scale(v: i64, by: f64) -> i64 {
    ((v as f64) * by).round().max(1.0) as i64
}

fn ratio(new: f32, old: f32) -> f64 {
    if old > 0.5 && new > 0.5 {
        (new / old) as f64
    } else {
        1.0
    }
}

/// `<wp:posOffset>` inside `<wp:position{axis}>` of `anchor`, moved by `delta` EMU.
fn move_offset(anchor: &str, axis: &str, delta: i64) -> String {
    if delta == 0 {
        return anchor.to_string();
    }
    let open = format!("<wp:position{axis}");
    let Some(ps) = anchor.find(&open) else { return anchor.to_string() };
    let close = format!("</wp:position{axis}>");
    let Some(pe) = anchor[ps..].find(&close).map(|j| ps + j) else { return anchor.to_string() };
    let block = &anchor[ps..pe];
    let Some(os) = block.find("<wp:posOffset>").map(|j| j + "<wp:posOffset>".len()) else { return anchor.to_string() };
    let Some(oe) = block[os..].find("</wp:posOffset>").map(|j| os + j) else { return anchor.to_string() };
    let old: i64 = block[os..oe].trim().parse().unwrap_or(0);
    format!("{}{}{}", &anchor[..ps + os], old + delta, &anchor[ps + oe..])
}

/// Every `<{name} cx=".." cy="..">` in `xml` scaled.
fn scale_ext(xml: &str, name: &str, sx: f64, sy: f64) -> String {
    let open = format!("<{name} ");
    let mut out = String::with_capacity(xml.len());
    let mut from = 0;
    while let Some(i) = xml[from..].find(&open) {
        let s = from + i;
        let e = xml[s..].find('>').map(|j| s + j + 1).unwrap_or(xml.len());
        let mut tag = xml[s..e].to_string();
        for (a, f) in [("cx", sx), ("cy", sy)] {
            if let Some((vi, vj)) = attr(&tag, a) {
                if let Ok(v) = tag[vi..vj].parse::<i64>() {
                    tag = set_attr(&tag, a, &scale(v, f).to_string());
                }
            }
        }
        out.push_str(&xml[from..s]);
        out.push_str(&tag);
        from = e;
    }
    out.push_str(&xml[from..]);
    out
}

fn wrap_xml(wrap: &str) -> &'static str {
    match wrap {
        "square" => r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        "topbottom" => "<wp:wrapTopAndBottom/>",
        _ => "<wp:wrapNone/>",
    }
}

/// The anchor with its wrap element replaced.
fn replace_wrap(anchor: &str, wrap: &str) -> String {
    for name in ["wrapNone", "wrapSquare", "wrapTopAndBottom", "wrapTight", "wrapThrough"] {
        let open = format!("<wp:{name}");
        if let Some(s) = anchor.find(&open) {
            let tag_end = anchor[s..].find('>').map(|j| s + j + 1).unwrap_or(anchor.len());
            let e = if anchor[s..tag_end].ends_with("/>") {
                tag_end
            } else {
                let close = format!("</wp:{name}>");
                anchor[tag_end..].find(&close).map(|j| tag_end + j + close.len()).unwrap_or(tag_end)
            };
            return format!("{}{}{}", &anchor[..s], wrap_xml(wrap), &anchor[e..]);
        }
    }
    anchor.to_string()
}

fn patch_anchor(anchor: &str, ed: &KeanImageEdit) -> String {
    let [ox, oy, ow, oh] = ed.orig;
    let (sx, sy) = (ratio(ed.w_px, ow), ratio(ed.h_px, oh));
    let mut a = anchor.to_string();
    let tag_end = a.find('>').unwrap_or(a.len());
    let start = set_attr(&a[..=tag_end.min(a.len() - 1)], "behindDoc", if ed.behind { "1" } else { "0" });
    a = format!("{}{}", start, &a[tag_end + 1..]);
    a = move_offset(&a, "H", ((ed.x_px - ox) as f64 * EMU_PER_PX).round() as i64);
    a = move_offset(&a, "V", ((ed.y_px - oy) as f64 * EMU_PER_PX).round() as i64);
    if (sx - 1.0).abs() > 1e-3 || (sy - 1.0).abs() > 1e-3 {
        a = scale_ext(&a, "wp:extent", sx, sy);
        a = scale_ext(&a, "a:ext", sx, sy);
    }
    if !ed.wrap.is_empty() {
        a = replace_wrap(&a, &ed.wrap);
    }
    a
}

/// A VML `style` value with one property set.
fn style_set(style: &str, prop: &str, value: &str) -> String {
    let mut parts: Vec<String> = style.split(';').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    let key = format!("{prop}:");
    match parts.iter_mut().find(|p| p.replace(' ', "").to_lowercase().starts_with(&key)) {
        Some(p) => *p = format!("{prop}:{value}"),
        None => parts.push(format!("{prop}:{value}")),
    }
    parts.join(";")
}

fn style_pt(style: &str, prop: &str) -> Option<f64> {
    let key = format!("{prop}:");
    style.split(';').map(|p| p.trim().replace(' ', "")).find(|p| p.to_lowercase().starts_with(&key)).and_then(|p| {
        let v = &p[key.len()..];
        let n: f64 = v.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse().ok()?;
        Some(if v.ends_with("in") { n * 72.0 } else if v.ends_with("px") { n * PT_PER_PX } else { n })
    })
}

fn patch_vml(shape_tag: &str, ed: &KeanImageEdit) -> String {
    let Some((i, j)) = attr(shape_tag, "style") else { return shape_tag.to_string() };
    let mut st = shape_tag[i..j].to_string();
    let [ox, oy, ow, oh] = ed.orig;
    for (prop, d) in [("margin-left", ed.x_px - ox), ("margin-top", ed.y_px - oy)] {
        if d.abs() > 0.01 {
            let cur = style_pt(&st, prop).unwrap_or(0.0);
            st = style_set(&st, prop, &format!("{:.1}pt", cur + d as f64 * PT_PER_PX));
        }
    }
    for (prop, r) in [("width", ratio(ed.w_px, ow)), ("height", ratio(ed.h_px, oh))] {
        if (r - 1.0).abs() > 1e-3 {
            if let Some(cur) = style_pt(&st, prop) {
                st = style_set(&st, prop, &format!("{:.1}pt", cur * r));
            }
        }
    }
    let z = style_pt(&st, "z-index").unwrap_or(1.0).abs().max(1.0) as i64;
    st = style_set(&st, "z-index", &(if ed.behind { -z } else { z }).to_string());
    format!("{}{}{}", &shape_tag[..i], st, &shape_tag[j..])
}

/// The paragraph XML with the edits applied.
pub fn patch_pictures(p_xml: &str, edits: &[KeanImageEdit]) -> String {
    if edits.is_empty() {
        return p_xml.to_string();
    }
    let pics = pictures(p_xml);
    // (start, end, replacement), applied from the last one backwards.
    let mut changes: Vec<(usize, usize, String)> = Vec::new();
    for ed in edits {
        let Some(&(pos, vml)) = pics.get(ed.source) else { continue };
        if ed.remove {
            if let Some((s, e)) = enclosing(p_xml, pos, "w:r") {
                changes.push((s, e, String::new()));
            }
            continue;
        }
        if vml {
            if let Some((s, _)) = enclosing(p_xml, pos, "v:shape") {
                let tag_end = p_xml[s..].find('>').map(|j| s + j + 1).unwrap_or(p_xml.len());
                changes.push((s, tag_end, patch_vml(&p_xml[s..tag_end], ed)));
            }
        } else if let Some((s, e)) = enclosing(p_xml, pos, "wp:anchor") {
            changes.push((s, e, patch_anchor(&p_xml[s..e], ed)));
        }
    }
    changes.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = p_xml.to_string();
    let mut last_start = usize::MAX;
    for (s, e, r) in changes {
        if e > last_start {
            continue; // overlapping (two edits of one run): keep the later one
        }
        out.replace_range(s..e, &r);
        last_start = s;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = r#"<w:p><w:r><w:drawing><wp:anchor distT="0" behindDoc="1" simplePos="0"><wp:positionH relativeFrom="column"><wp:posOffset>952500</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="1000000" cy="1000000"/><wp:wrapNone/><wp:docPr id="1" name="Garuda"/><a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip r:embed="rId5"/></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1000000" cy="1000000"/></a:xfrm></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r><w:r><w:t>ข้อความ</w:t></w:r></w:p>"#;

    fn edit() -> KeanImageEdit {
        KeanImageEdit { source: 0, x_px: 110.0, y_px: 10.0, w_px: 200.0, h_px: 100.0, orig: [100.0, 0.0, 100.0, 100.0], behind: false, wrap: "square".into(), ..Default::default() }
    }

    #[test]
    fn anchored_picture_moves_resizes_and_rewraps() {
        let out = patch_pictures(P, &[edit()]);
        assert!(out.contains("<wp:posOffset>1047750</wp:posOffset>"), "{out}");
        assert!(out.contains("<wp:posOffset>95250</wp:posOffset>"), "{out}");
        assert!(out.contains(r#"<wp:extent cx="2000000" cy="1000000"/>"#), "{out}");
        assert!(out.contains(r#"<a:ext cx="2000000" cy="1000000"/>"#), "{out}");
        assert!(out.contains(r#"behindDoc="0""#), "{out}");
        assert!(out.contains(r#"<wp:wrapSquare wrapText="bothSides"/>"#) && !out.contains("wrapNone"), "{out}");
        assert!(out.contains("ข้อความ") && out.contains(r#"r:embed="rId5""#));
    }

    #[test]
    fn removed_picture_drops_its_run_only() {
        let out = patch_pictures(P, &[KeanImageEdit { source: 0, remove: true, ..Default::default() }]);
        assert!(!out.contains("wp:anchor"), "{out}");
        assert!(out.contains("<w:r><w:t>ข้อความ</w:t></w:r>"), "{out}");
    }

    #[test]
    fn vml_picture_style_is_patched() {
        let xml = r#"<w:p><w:r><w:pict><v:shape id="x" style="position:absolute;margin-left:10pt;margin-top:0;width:100pt;height:100pt;z-index:3"><v:imagedata r:id="rId7" o:title=""/></v:shape></w:pict></w:r></w:p>"#;
        let ed = KeanImageEdit { source: 0, x_px: 20.0, y_px: 0.0, w_px: 50.0, h_px: 50.0, orig: [0.0, 0.0, 100.0, 100.0], behind: true, ..Default::default() };
        let out = patch_pictures(xml, &[ed]);
        assert!(out.contains("margin-left:25.0pt"), "{out}");
        assert!(out.contains("width:50.0pt") && out.contains("height:50.0pt"), "{out}");
        assert!(out.contains("z-index:-3"), "{out}");
    }

    #[test]
    fn pictures_in_fallbacks_are_not_counted() {
        let xml = r#"<w:p><w:r><mc:AlternateContent><mc:Choice><w:drawing><wp:anchor><a:blip r:embed="rId1"/></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:imagedata r:id="rId1"/></w:pict></mc:Fallback></mc:AlternateContent></w:r><w:r><w:drawing><wp:inline><a:blip r:embed="rId2"/></wp:inline></w:drawing></w:r></w:p>"#;
        let p = pictures(xml);
        assert_eq!(p.len(), 2);
        assert!(!p[0].1 && !p[1].1);
    }
}
