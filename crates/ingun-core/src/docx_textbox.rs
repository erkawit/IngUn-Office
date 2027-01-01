//! Writes text box edits back into a paragraph's original XML.
//!
//! The editor shows each text box of a paragraph with its position among the paragraph's
//! text boxes (`source_box`), counted the way the reader counts them: every outermost
//! `w:txbxContent` outside an `mc:Fallback`. A changed box is patched in place, so the
//! rest of Word's shape markup (fills, wrapping, effects, the VML fallback) is kept:
//!
//! * text: the box's `w:txbxContent` (and its fallback copy) gets the edited paragraphs,
//!   reusing the original XML of paragraphs the user did not touch;
//! * position and size: moved by the difference from where the box was when opened, in
//!   `wp:posOffset` / `wp:extent` / `a:ext` (EMU) and in the VML `style` (pt);
//! * border and layer: `a:ln` and `behindDoc`, or VML `stroked` and `z-index`.
//!
//! A deleted box drops the run that holds it. A new box is written as a VML text box,
//! which every Word version and LibreOffice read.

use super::{new_paragraph_xml, regenerated_paragraph, scan_children, MediaSink};
use crate::models::{KeanFloatingBox, KeanParagraph};
use quick_xml::events::Event;
use quick_xml::Reader;

const EMU_PER_PX: f32 = 9525.0;
const PT_PER_PX: f32 = 0.75;
const VML_SHAPES: [&str; 4] = ["shape", "rect", "roundrect", "oval"];

/// An element found in a fragment: byte range, end of its start tag, and whether it sits
/// inside an `mc:Fallback`.
#[derive(Debug, Clone)]
struct Found {
    name: String,
    start: usize,
    tag_end: usize,
    end: usize,
    in_fallback: bool,
    depth_in_same: usize,
}

/// Every element in `xml[start..end]` whose local name is in `names`, in document order.
/// `depth_in_same` counts enclosing elements of the same name (0 = outermost).
fn find_elements(xml: &str, start: usize, end: usize, names: &[&str]) -> Vec<Found> {
    let frag = &xml[start..end];
    let mut reader = Reader::from_str(frag);
    reader.config_mut().trim_text(false);
    let mut out: Vec<Found> = Vec::new();
    // Open elements: (local name, index into `out` if wanted).
    let mut stack: Vec<(String, Option<usize>)> = Vec::new();
    let mut fallback = 0usize;
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = local(e.name().as_ref());
                let after = reader.buffer_position() as usize;
                let wanted = names.contains(&name.as_str());
                let idx = if wanted {
                    let same = stack.iter().filter(|(n, _)| *n == name).count();
                    out.push(Found { name: name.clone(), start: start + before, tag_end: start + after, end: start + after, in_fallback: fallback > 0, depth_in_same: same });
                    Some(out.len() - 1)
                } else {
                    None
                };
                if name == "Fallback" {
                    fallback += 1;
                }
                stack.push((name, idx));
            }
            Ok(Event::Empty(e)) => {
                let name = local(e.name().as_ref());
                if names.contains(&name.as_str()) {
                    let after = reader.buffer_position() as usize;
                    let same = stack.iter().filter(|(n, _)| *n == name).count();
                    out.push(Found { name, start: start + before, tag_end: start + after, end: start + after, in_fallback: fallback > 0, depth_in_same: same });
                }
            }
            Ok(Event::End(_)) => {
                if let Some((name, idx)) = stack.pop() {
                    if name == "Fallback" {
                        fallback = fallback.saturating_sub(1);
                    }
                    if let Some(i) = idx {
                        out[i].end = start + reader.buffer_position() as usize;
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn local(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw);
    match s.rfind(':') {
        Some(i) => s[i + 1..].to_string(),
        None => s.to_string(),
    }
}

/// Outermost text boxes in `xml[start..end]`, split into (main copies, fallback copies).
fn text_boxes(xml: &str, start: usize, end: usize) -> (Vec<Found>, Vec<Found>) {
    let all: Vec<Found> = find_elements(xml, start, end, &["txbxContent"]).into_iter().filter(|f| f.depth_in_same == 0).collect();
    all.into_iter().partition(|f| !f.in_fallback)
}

// ------------------------------------------------------------------ attributes

/// Value of attribute `name` (qualified, e.g. `behindDoc` or `o:spt`) in a start tag.
fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!(" {}=", name);
    let i = tag.find(&needle)? + needle.len();
    let q = tag[i..].chars().next()?;
    if q != '"' && q != '\'' {
        return None;
    }
    let rest = &tag[i + 1..];
    let j = rest.find(q)?;
    Some(rest[..j].to_string())
}

/// The start tag with attribute `name` set to `value` (added before the closing `>`).
fn set_attr(tag: &str, name: &str, value: &str) -> String {
    let needle = format!(" {}=", name);
    if let Some(i) = tag.find(&needle) {
        let vstart = i + needle.len();
        if let Some(q) = tag[vstart..].chars().next() {
            if let Some(len) = tag[vstart + 1..].find(q) {
                let vend = vstart + 1 + len;
                return format!("{}\"{}\"{}", &tag[..vstart], xml_attr_escape(value), &tag[vend + 1..]);
            }
        }
    }
    let close = if tag.ends_with("/>") { tag.len() - 2 } else { tag.len() - 1 };
    format!("{} {}=\"{}\"{}", &tag[..close], name, xml_attr_escape(value), &tag[close..])
}

fn xml_attr_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}

// ------------------------------------------------------------------ VML style

/// A CSS length in VML style → points.
fn css_len_pt(v: &str) -> Option<f32> {
    let v = v.trim();
    let (num, unit) = v.split_at(v.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(v.len()));
    let n: f32 = num.trim().parse().ok()?;
    Some(match unit {
        "pt" => n,
        "px" => n * PT_PER_PX,
        "in" => n * 72.0,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "pc" => n * 12.0,
        // Unitless VML lengths are EMU-like "internal units"; treat as pt, as Word does.
        _ => n,
    })
}

fn style_props(style: &str) -> Vec<(String, String)> {
    style
        .split(';')
        .filter_map(|kv| {
            let (k, v) = kv.split_once(':')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

fn style_string(props: &[(String, String)]) -> String {
    props.iter().map(|(k, v)| format!("{}:{}", k, v)).collect::<Vec<_>>().join(";")
}

fn set_prop(props: &mut Vec<(String, String)>, key: &str, value: String) {
    if let Some(p) = props.iter_mut().find(|(k, _)| k == key) {
        p.1 = value;
    } else {
        props.push((key.to_string(), value));
    }
}

fn fmt_pt(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if (r - r.round()).abs() < 0.001 {
        format!("{}pt", r.round() as i64)
    } else {
        format!("{}pt", r)
    }
}

// ------------------------------------------------------------------ patches

#[derive(Default)]
struct Geometry {
    dx_px: f32,
    dy_px: f32,
    new_w_px: Option<f32>,
    new_h_px: Option<f32>,
    new_x_px: f32,
    new_y_px: f32,
    border: Option<bool>,
    behind: Option<bool>,
}

impl Geometry {
    fn between(o: &KeanFloatingBox, e: &KeanFloatingBox) -> Self {
        let dx = e.offset_x_px - o.offset_x_px;
        let dy = e.offset_y_px - o.offset_y_px;
        Geometry {
            dx_px: if dx.abs() > 0.5 { dx } else { 0.0 },
            dy_px: if dy.abs() > 0.5 { dy } else { 0.0 },
            new_w_px: ((e.width_px - o.width_px).abs() > 0.5 && e.width_px > 4.0).then_some(e.width_px),
            new_h_px: ((e.height_px - o.height_px).abs() > 0.5 && e.height_px > 4.0).then_some(e.height_px),
            new_x_px: e.offset_x_px,
            new_y_px: e.offset_y_px,
            border: (e.has_border != o.has_border).then_some(e.has_border),
            behind: (e.behind_doc != o.behind_doc).then_some(e.behind_doc),
        }
    }

    fn is_empty(&self) -> bool {
        self.dx_px == 0.0 && self.dy_px == 0.0 && self.new_w_px.is_none() && self.new_h_px.is_none() && self.border.is_none() && self.behind.is_none()
    }
}

/// Replaces `xml[s..e]` with `with`.
fn splice(xml: &str, s: usize, e: usize, with: &str) -> String {
    format!("{}{}{}", &xml[..s], with, &xml[e..])
}

/// Applies `g` to the DrawingML anchor and the VML shapes inside `run`. The run holds a
/// single text box (the usual case), so every shape in it belongs to that box.
fn patch_geometry(run: &str, g: &Geometry) -> String {
    let mut x = run.to_string();

    // --- DrawingML (wp:anchor), edited from the last element back so offsets hold.
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for a in find_elements(&x, 0, x.len(), &["anchor"]).into_iter().filter(|f| !f.in_fallback) {
        if let Some(b) = g.behind {
            let tag = &x[a.start..a.tag_end];
            edits.push((a.start, a.tag_end, set_attr(tag, "behindDoc", if b { "1" } else { "0" })));
        }
        for (pos_name, delta, absolute) in [("positionH", g.dx_px, g.new_x_px), ("positionV", g.dy_px, g.new_y_px)] {
            if delta == 0.0 {
                continue;
            }
            let Some(pos) = find_elements(&x, a.tag_end, a.end, &[pos_name]).into_iter().next() else { continue };
            let inner = &x[pos.tag_end..pos.end];
            if let Some(off) = find_elements(&x, pos.tag_end, pos.end, &["posOffset"]).into_iter().next() {
                let val: f64 = x[off.tag_end..off.end].split('<').next().unwrap_or("0").trim().parse().unwrap_or(0.0);
                let new_val = (val + (delta * EMU_PER_PX) as f64).round() as i64;
                let close = x[off.tag_end..off.end].rfind('<').map(|i| off.tag_end + i).unwrap_or(off.end);
                edits.push((off.tag_end, close, new_val.to_string()));
            } else if inner.contains("align") {
                // Aligned (left / center …): replace by an explicit offset at the new place.
                if let Some(al) = find_elements(&x, pos.tag_end, pos.end, &["align"]).into_iter().next() {
                    let prefix = x[al.start + 1..al.tag_end].split(':').next().filter(|p| !p.contains(' ') && !p.contains('>')).unwrap_or("wp");
                    let emu = (absolute * EMU_PER_PX).round() as i64;
                    edits.push((al.start, al.end, format!("<{p}:posOffset>{}</{p}:posOffset>", emu, p = prefix)));
                }
            }
        }
        if g.new_w_px.is_some() || g.new_h_px.is_some() {
            for ext in find_elements(&x, a.tag_end, a.end, &["extent", "ext"]) {
                // `a:ext` inside the shape's xfrm carries cx/cy; other `ext` (extLst items) do not.
                let tag = &x[ext.start..ext.tag_end];
                if attr(tag, "cx").is_none() {
                    continue;
                }
                let mut t = tag.to_string();
                if let Some(w) = g.new_w_px {
                    t = set_attr(&t, "cx", &((w * EMU_PER_PX).round() as i64).to_string());
                }
                if let Some(h) = g.new_h_px {
                    t = set_attr(&t, "cy", &((h * EMU_PER_PX).round() as i64).to_string());
                }
                edits.push((ext.start, ext.tag_end, t));
            }
        }
        if let Some(b) = g.border {
            for sp in find_elements(&x, a.tag_end, a.end, &["spPr"]).into_iter().filter(|f| f.tag_end < f.end) {
                let ln_new = if b {
                    r#"<a:ln w="6350"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#.to_string()
                } else {
                    "<a:ln><a:noFill/></a:ln>".to_string()
                };
                let kids = find_elements(&x, sp.tag_end, sp.end, &["ln", "effectLst", "effectDag", "scene3d", "sp3d", "extLst"]);
                if let Some(ln) = kids.iter().find(|k| k.name == "ln" && k.depth_in_same == 0) {
                    edits.push((ln.start, ln.end, ln_new));
                } else {
                    let close = x[..sp.end].rfind('<').unwrap_or(sp.end);
                    let at = kids.iter().map(|k| k.start).min().unwrap_or(close);
                    edits.push((at, at, ln_new));
                }
                break;
            }
        }
    }
    edits.sort_by(|a, b| b.0.cmp(&a.0));
    for (s, e, with) in edits {
        x = splice(&x, s, e, &with);
    }

    // --- VML shapes (the whole run, fallback copies included).
    let shapes = find_elements(&x, 0, x.len(), &VML_SHAPES);
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for s in shapes {
        let tag = &x[s.start..s.tag_end];
        let Some(style) = attr(tag, "style") else { continue };
        if !style.contains("position:absolute") {
            continue;
        }
        let mut props = style_props(&style);
        let get = |props: &Vec<(String, String)>, k: &str| props.iter().find(|(n, _)| n == k).and_then(|(_, v)| css_len_pt(v));
        if g.dx_px != 0.0 {
            let v = get(&props, "margin-left").unwrap_or(0.0) + g.dx_px * PT_PER_PX;
            set_prop(&mut props, "margin-left", fmt_pt(v));
        }
        if g.dy_px != 0.0 {
            let v = get(&props, "margin-top").unwrap_or(0.0) + g.dy_px * PT_PER_PX;
            set_prop(&mut props, "margin-top", fmt_pt(v));
        }
        if let Some(w) = g.new_w_px {
            set_prop(&mut props, "width", fmt_pt(w * PT_PER_PX));
        }
        if let Some(h) = g.new_h_px {
            set_prop(&mut props, "height", fmt_pt(h * PT_PER_PX));
        }
        if let Some(b) = g.behind {
            let z = if b { "-251658240" } else { "251659264" };
            set_prop(&mut props, "z-index", z.to_string());
        }
        let mut t = set_attr(tag, "style", &style_string(&props));
        if let Some(b) = g.border {
            t = set_attr(&t, "stroked", if b { "t" } else { "f" });
            if b && attr(&t, "strokecolor").is_none() {
                t = set_attr(&t, "strokecolor", "black");
            }
        }
        edits.push((s.start, s.tag_end, t));
    }
    edits.sort_by(|a, b| b.0.cmp(&a.0));
    for (s, e, with) in edits {
        x = splice(&x, s, e, &with);
    }
    x
}

/// New inner XML for a text box whose text changed.
fn box_inner_xml(orig_inner: Option<(&str, usize, usize)>, orig_box: Option<&KeanFloatingBox>, edited: &KeanFloatingBox, media: &mut MediaSink) -> String {
    // Original paragraphs of the box, when they line up with what the reader saw.
    let mut orig_ps: Vec<&str> = Vec::new();
    if let (Some((xml, s, e)), Some(ob)) = (orig_inner, orig_box) {
        if let Ok(kids) = scan_children(xml, s, e, true) {
            let only_paras = kids.iter().all(|k| k.name == "p" || !matches!(k.name.as_str(), "tbl"));
            let ps: Vec<&str> = kids.iter().filter(|k| k.name == "p").map(|k| &xml[k.start..k.end]).collect();
            if only_paras && ps.len() == ob.paragraphs.len() {
                orig_ps = ps;
            }
        }
    }
    let mut out = String::new();
    for ep in &edited.paragraphs {
        let j = ep.source_index.filter(|&j| j < orig_ps.len());
        match j {
            Some(j) if ep.source_unchanged => out.push_str(orig_ps[j]),
            Some(j) => out.push_str(&regenerated_paragraph(orig_ps[j], orig_box.and_then(|b| b.paragraphs.get(j)), ep, media)),
            None => out.push_str(&new_paragraph_xml(ep, media)),
        }
    }
    if out.is_empty() {
        out.push_str("<w:p/>");
    }
    out
}

fn text_changed(orig: Option<&KeanFloatingBox>, edited: &KeanFloatingBox) -> bool {
    match orig {
        None => true,
        Some(o) => o.paragraphs.len() != edited.paragraphs.len() || edited.paragraphs.iter().enumerate().any(|(i, p)| !p.source_unchanged || p.source_index != Some(i)),
    }
}

/// Puts `inner` into the `idx`-th main text box of `run` and its fallback copy.
fn replace_box_text(run: &str, idx: usize, inner: &str) -> String {
    let (main, fallback) = text_boxes(run, 0, run.len());
    let mut targets: Vec<Found> = Vec::new();
    if let Some(m) = main.get(idx) {
        targets.push(m.clone());
    }
    if let Some(f) = fallback.get(idx) {
        targets.push(f.clone());
    }
    targets.sort_by(|a, b| b.start.cmp(&a.start));
    let mut x = run.to_string();
    for t in targets {
        if t.tag_end >= t.end {
            // `<w:txbxContent/>`: expand it.
            let open = x[t.start..t.end].trim_end_matches("/>").to_string() + ">";
            let name = x[t.start + 1..].split(|c: char| c.is_whitespace() || c == '/' || c == '>').next().unwrap_or("w:txbxContent").to_string();
            x = splice(&x, t.start, t.end, &format!("{}{}</{}>", open, inner, name));
        } else {
            let close = x[..t.end].rfind('<').unwrap_or(t.end);
            x = splice(&x, t.tag_end, close, inner);
        }
    }
    x
}

/// A new text box as a VML run.
fn new_box_run(b: &KeanFloatingBox, n: u32, media: &mut MediaSink) -> String {
    let inner = box_inner_xml(None, None, b, media);
    let z = if b.behind_doc { -251658240i64 } else { 251659264i64 + n as i64 };
    let style = format!(
        "position:absolute;margin-left:{};margin-top:{};width:{};height:{};z-index:{};mso-position-horizontal-relative:text;mso-position-vertical-relative:text;mso-wrap-style:square",
        fmt_pt(b.offset_x_px * PT_PER_PX),
        fmt_pt(b.offset_y_px * PT_PER_PX),
        fmt_pt(b.width_px.max(12.0) * PT_PER_PX),
        fmt_pt(b.height_px.max(12.0) * PT_PER_PX),
        z
    );
    let stroke = if b.has_border { r#"stroked="t" strokecolor="black" strokeweight=".5pt""# } else { r#"stroked="f""# };
    format!(
        concat!(
            r#"<w:r><w:pict>"#,
            r#"<v:shapetype id="IngUnTbType{n}" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="IngUnTextBox{n}" o:spid="_x0000_s{spid}" type="#IngUnTbType{n}" style="{style}" filled="f" {stroke}>"##,
            r#"<v:textbox inset="4pt,2pt,4pt,2pt"><w:txbxContent>{inner}</w:txbxContent></v:textbox>"#,
            r#"</v:shape></w:pict></w:r>"#
        ),
        n = n,
        spid = 3000 + n,
        style = style,
        stroke = stroke,
        inner = inner
    )
}

/// True when the edited paragraph asks for any text box change.
pub(super) fn has_box_edits(p: &KeanParagraph) -> bool {
    !p.deleted_boxes.is_empty() || p.floating_boxes.iter().any(|b| b.changed || is_new_box(b))
}

fn is_new_box(b: &KeanFloatingBox) -> bool {
    b.source_box.is_none() && !b.is_line && !b.paragraphs.is_empty()
}

/// Applies the text box edits of `edited` to `p_xml` (the paragraph as about to be
/// written). `orig` is the paragraph as the reader saw it when the file was opened.
/// `next_id` numbers new VML shapes. Returns the paragraph unchanged on anything odd.
pub(super) fn apply_box_edits(p_xml: String, orig: Option<&KeanParagraph>, edited: &KeanParagraph, media: &mut MediaSink, next_id: &mut u32) -> String {
    if !has_box_edits(edited) {
        return p_xml;
    }
    let Some((ps, pe)) = super::inner_range(&p_xml, 0, p_xml.len(), "p") else {
        return p_xml;
    };
    let Ok(kids) = scan_children(&p_xml, ps, pe, false) else {
        return p_xml;
    };

    // Which run holds text box number `ord`, and which box of that run it is.
    let mut where_box: Vec<(usize, usize)> = Vec::new(); // index = ord
    for (ki, k) in kids.iter().enumerate() {
        let (main, _) = text_boxes(&p_xml, k.start, k.end);
        for i in 0..main.len() {
            where_box.push((ki, i));
        }
    }
    let boxes_in_kid = |ki: usize| where_box.iter().filter(|(k, _)| *k == ki).count();

    let orig_box = |ord: usize| orig.and_then(|o| o.floating_boxes.iter().find(|b| b.source_box == Some(ord)));

    // New XML per child, only for children that change.
    let mut new_kid: Vec<Option<String>> = vec![None; kids.len()];
    for (ord, &(ki, bi)) in where_box.iter().enumerate() {
        let deleted = edited.deleted_boxes.contains(&ord);
        let edit = edited.floating_boxes.iter().find(|b| b.source_box == Some(ord) && b.changed);
        if !deleted && edit.is_none() {
            continue;
        }
        let k = &kids[ki];
        let cur = new_kid[ki].clone().unwrap_or_else(|| p_xml[k.start..k.end].to_string());
        if deleted {
            if boxes_in_kid(ki) == 1 {
                new_kid[ki] = Some(String::new());
            }
            // A run with several boxes (a group) is kept whole rather than broken.
            continue;
        }
        let e = edit.expect("checked");
        let ob = orig_box(ord);
        let mut x = cur;
        if text_changed(ob, e) {
            let (main, _) = text_boxes(&x, 0, x.len());
            let inner = match main.get(bi) {
                Some(m) if m.tag_end < m.end => {
                    let close = x[..m.end].rfind('<').unwrap_or(m.end);
                    box_inner_xml(Some((&x, m.tag_end, close)), ob, e, media)
                }
                _ => box_inner_xml(None, ob, e, media),
            };
            x = replace_box_text(&x, bi, &inner);
        }
        if let Some(ob) = ob {
            let g = Geometry::between(ob, e);
            if !g.is_empty() && boxes_in_kid(ki) == 1 {
                x = patch_geometry(&x, &g);
            }
        }
        new_kid[ki] = Some(x);
    }

    let mut out = String::with_capacity(p_xml.len() + 512);
    let mut pos = 0usize;
    for (ki, k) in kids.iter().enumerate() {
        if let Some(x) = &new_kid[ki] {
            out.push_str(&p_xml[pos..k.start]);
            out.push_str(x);
            pos = k.end;
        }
    }
    // New boxes go at the end of the paragraph's content.
    let mut added = String::new();
    for b in edited.floating_boxes.iter().filter(|b| is_new_box(b)) {
        *next_id += 1;
        added.push_str(&new_box_run(b, *next_id, media));
    }
    if added.is_empty() {
        out.push_str(&p_xml[pos..]);
    } else {
        out.push_str(&p_xml[pos..pe]);
        out.push_str(&added);
        out.push_str(&p_xml[pe..]);
    }
    out
}

/// True when the rewritten paragraphs added VML text boxes (the `v:` and `o:` prefixes).
pub(super) fn uses_new_vml(xml: &str) -> bool {
    xml.contains("<v:shape id=\"IngUnTextBox")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_edits_keep_other_properties() {
        let g = Geometry { dx_px: 10.0, dy_px: -4.0, new_w_px: Some(200.0), behind: Some(false), border: Some(true), ..Default::default() };
        let run = r#"<w:r><w:pict><v:shape id="x" style="position:absolute;margin-left:10pt;margin-top:5pt;width:100pt;height:20pt;z-index:-1;mso-wrap-style:square" stroked="f"><v:textbox><w:txbxContent><w:p/></w:txbxContent></v:textbox></v:shape></w:pict></w:r>"#;
        let out = patch_geometry(run, &g);
        assert!(out.contains("margin-left:17.5pt"), "{}", out);
        assert!(out.contains("margin-top:2pt"), "{}", out);
        assert!(out.contains("width:150pt"), "{}", out);
        assert!(out.contains("z-index:251659264"), "{}", out);
        assert!(out.contains("mso-wrap-style:square"), "{}", out);
        assert!(out.contains(r#"stroked="t""#), "{}", out);
    }

    #[test]
    fn drawingml_offsets_move_by_the_difference() {
        let g = Geometry { dx_px: 20.0, dy_px: 0.0, behind: Some(true), border: Some(false), ..Default::default() };
        let run = r#"<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor behindDoc="0" distT="0"><wp:positionH relativeFrom="column"><wp:posOffset>95250</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="100" cy="100"/><a:graphic><a:graphicData><wps:wsp><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm><a:prstGeom prst="rect"/><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p/></w:txbxContent></wps:txbx></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:rect style="position:absolute;margin-left:7.5pt;margin-top:0;width:10pt;height:10pt;z-index:1"><v:textbox><w:txbxContent><w:p/></w:txbxContent></v:textbox></v:rect></w:pict></mc:Fallback></mc:AlternateContent></w:r>"#;
        let out = patch_geometry(run, &g);
        assert!(out.contains("<wp:posOffset>285750</wp:posOffset>"), "{}", out);
        assert!(out.contains(r#"behindDoc="1""#), "{}", out);
        assert!(out.contains("<a:ln><a:noFill/></a:ln>"), "{}", out);
        assert!(out.contains("margin-left:22.5pt"), "{}", out);
        assert!(out.contains("z-index:-251658240"), "{}", out);
    }

    #[test]
    fn text_goes_into_both_copies() {
        let run = r#"<w:r><mc:AlternateContent><mc:Choice><w:txbxContent><w:p><w:r><w:t>a</w:t></w:r></w:p></w:txbxContent></mc:Choice><mc:Fallback><w:txbxContent><w:p><w:r><w:t>a</w:t></w:r></w:p></w:txbxContent></mc:Fallback></mc:AlternateContent></w:r>"#;
        let out = replace_box_text(run, 0, "<w:p><w:r><w:t>b</w:t></w:r></w:p>");
        assert_eq!(out.matches("<w:t>b</w:t>").count(), 2, "{}", out);
        assert!(!out.contains("<w:t>a</w:t>"));
    }
}
