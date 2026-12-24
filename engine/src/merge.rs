//! Merges several PDFs. Page content is copied as it is; links, bookmarks, layers and forms keep working.
use crate::{is_signed, save_mode, dict, array, name, damaged, EngineError, Control};
use qpdf::{ObjectStreamMode, QPdf, QPdfArray, QPdfDictionary, QPdfObject, QPdfObjectLike, QPdfObjectType as Kind};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;

pub struct Part {
    /// Used as the title in the bookmarks
    pub name: String,
    pub data: Vec<u8>,
}

/// Number of pages and whether there is a digital signature, without reading the page content
pub fn inspect(b: &[u8]) -> Result<(usize, bool), EngineError> {
    let pdf = QPdf::read_from_memory(b).map_err(damaged)?;
    match pdf.get_num_pages().map_err(damaged)? {
        0 => Err(EngineError::Damaged("no pages".into())),
        n => Ok((n as usize, is_signed(&pdf))),
    }
}

pub fn merge(parts: &[Part], k: &Control) -> Result<Vec<u8>, EngineError> {
    let result = QPdf::empty();
    let root = result.get_root().ok_or(EngineError::Damaged("empty document".into()))?;
    let (mut chapters, mut fields, mut version) = (vec![], vec![], "1.5".to_string());
    let (fonts, layers) = (result.new_dictionary(), Layers::copy(&result));
    let mut da = None;
    for (i, b) in parts.iter().enumerate() {
        if k.cancel.load(Relaxed) {
            return Err(EngineError::Cancelled);
        }
        let source = QPdf::read_from_memory(&b.data).map_err(damaged)?;
        let v = source.get_pdf_version();
        if v.len() == version.len() && v > version {
            version = v;
        }
        let source_root = source.get_root().ok_or(EngineError::Damaged("root".into()))?;
        let all = source.get_pages().map_err(damaged)?;
        let targets = named_targets(&source_root);
        for h in &all {
            for a in array(h.get("/Annots")).unwrap_or_default().into_iter().filter_map(|a| dict(Some(a))) {
                resolve(&a, &targets);
            }
            // Belongs to the old document structure that is not carried over, or is never displayed
            for x in ["/StructParents", "/Thumb", "/PieceInfo", "/B"] {
                h.remove(x);
            }
        }
        let outline = dict(source_root.get("/Outlines"));
        if let Some(g) = &outline {
            walk_outline(g, &targets);
        }
        let start = result.get_num_pages().map_err(damaged)?;
        for h in &all {
            result.add_page(h, false).map_err(damaged)?;
        }
        let first = result.get_page(start).ok_or(EngineError::Damaged("pages".into()))?;
        chapters.push(make_chapter(&result, outline.as_ref(), &first, &b.name));
        layers.add(&result, &source_root);
        if let Some(f) = dict(source_root.get("/AcroForm")) {
            if let Some(o) = copy_fields(&result, &f, i) {
                fields.push(o);
                da = da.or(f.get("/DA").map(|o| result.copy_from_foreign(&o)));
                merge_fonts(&result, &fonts, dict(f.get("/DR")));
            }
        }
        (k.progress)(0.8 * (i + 1) as f32 / parts.len() as f32);
    }
    let outline: QPdfDictionary = result.new_dictionary_from([("/Type", result.new_name("/Outlines"))]).into_indirect().into();
    link(&result, &outline, &chapters);
    root.set("/Outlines", &outline);
    if !fields.is_empty() {
        let f = result.new_dictionary_from([("/Fields", QPdfObject::from(result.new_array_from(fields))), ("/DR", fonts.into())]);
        if let Some(d) = da {
            f.set("/DA", d);
        }
        root.set("/AcroForm", f.into_indirect());
    }
    layers.attach(&result, &root);
    if k.cancel.load(Relaxed) {
        return Err(EngineError::Cancelled);
    }
    let mode = parts.iter().map(|b| save_mode(&b.data)).find(|c| *c == ObjectStreamMode::Disable).unwrap_or(ObjectStreamMode::Generate);
    let r = result.writer().compress_streams(true).object_stream_mode(mode).minimum_pdf_version(&version).write_to_memory().map_err(damaged);
    (k.progress)(1.0);
    r
}

pub(crate) type Targets = HashMap<Vec<u8>, QPdfObject>;

/// Link targets written as names. The same name in two PDFs can point to different pages.
pub(crate) fn named_targets(root: &QPdfDictionary) -> Targets {
    let mut t = Targets::new();
    if let Some(d) = dict(root.get("/Dests")) {
        for n in d.keys() {
            if let Some(o) = d.get(&n) {
                t.insert(n.trim_start_matches('/').as_bytes().to_vec(), o);
            }
        }
    }
    let mut queue: Vec<_> = dict(root.get("/Names")).and_then(|n| dict(n.get("/Dests"))).into_iter().collect();
    let mut seen = HashSet::new();
    while let Some(d) = queue.pop() {
        if d.is_indirect() && !seen.insert(d.get_id()) {
            continue;
        }
        for p in array(d.get("/Names")).unwrap_or_default().chunks_exact(2) {
            if p[0].get_type() == Kind::String {
                t.insert(p[0].as_binary_string(), p[1].clone());
            }
        }
        queue.extend(array(d.get("/Kids")).unwrap_or_default().into_iter().filter_map(|o| dict(Some(o))));
    }
    t
}

/// Replace named targets with the actual page
pub(crate) fn resolve(d: &QPdfDictionary, t: &Targets) {
    let replace = |d: &QPdfDictionary, k: &str| {
        let Some(o) = d.get(k) else { return };
        let n = match o.get_type() {
            Kind::String => o.as_binary_string(),
            Kind::Name => o.as_name().trim_start_matches('/').as_bytes().to_vec(),
            _ => return,
        };
        match t.get(&n).and_then(|o| dict(Some(o.clone())).and_then(|d| d.get("/D")).or(Some(o.clone()))) {
            Some(o) if o.get_type() == Kind::Array => d.set(k, o),
            _ => d.remove(k),
        }
    };
    replace(d, "/Dest");
    if let Some(a) = dict(d.get("/A")).filter(|a| name(a, "/S").as_deref() == Some("/GoTo")) {
        replace(&a, "/D");
        a.remove("/SD"); // points into the old document structure
    }
}

/// Every bookmark, with a guard against lists that loop
pub(crate) fn walk_outline(root: &QPdfDictionary, t: &Targets) {
    let (mut queue, mut seen) = (vec![root.get("/First")], HashSet::new());
    while let Some(o) = queue.pop() {
        let Some(d) = dict(o) else { continue };
        if !seen.insert(d.get_id()) || seen.len() > 100_000 {
            continue;
        }
        resolve(&d, t);
        d.remove("/SE");
        queue.push(d.get("/Next"));
        queue.push(d.get("/First"));
    }
}

/// One chapter per file; its old bookmarks become the content of that chapter
fn make_chapter(p: &QPdf, outline: Option<&QPdfDictionary>, first: &QPdfDictionary, title: &str) -> QPdfDictionary {
    let b: QPdfDictionary = p.new_dictionary().into_indirect().into();
    b.set("/Title", p.new_utf8_string(title));
    b.set("/Dest", p.new_array_from([first.as_object().clone(), p.new_name("/Fit")]));
    let Some(g) = outline.filter(|g| g.get("/First").is_some_and(|o| o.is_indirect())) else { return b };
    let Some(g) = dict(Some(p.copy_from_foreign(g))) else { return b };
    let (mut current, mut n, mut seen) = (dict(g.get("/First")), 0, HashSet::new());
    while let Some(d) = current {
        if !seen.insert(d.get_id()) {
            break;
        }
        d.set("/Parent", &b);
        n += 1;
        current = dict(d.get("/Next"));
    }
    if let (Some(a), Some(z)) = (g.get("/First"), g.get("/Last")) {
        b.set("/First", a);
        b.set("/Last", z);
        b.set("/Count", p.new_integer(-n)); // closed until clicked
    }
    b
}

pub(crate) fn link(p: &QPdf, root: &QPdfDictionary, chapters: &[QPdfDictionary]) {
    for (i, b) in chapters.iter().enumerate() {
        b.set("/Parent", root);
        if i > 0 {
            b.set("/Prev", &chapters[i - 1]);
        }
        if let Some(n) = chapters.get(i + 1) {
            b.set("/Next", n);
        }
    }
    if let (Some(a), Some(z)) = (chapters.first(), chapters.last()) {
        root.set("/First", a);
        root.set("/Last", z);
        root.set("/Count", p.new_integer(chapters.len() as i64));
    }
}

/// The fields of one file are wrapped in one parent, so that equal names in two forms do not overwrite each other.
/// Digital signatures are left out because they are no longer valid; their picture still shows on the page.
fn copy_fields(p: &QPdf, f: &QPdfDictionary, to: usize) -> Option<QPdfObject> {
    let parent: QPdfDictionary = p.new_dictionary_from([("/T", p.new_utf8_string(&format!("file{}", to + 1)))]).into_indirect().into();
    let children: QPdfArray = p.new_array();
    for o in array(f.get("/Fields")).unwrap_or_default() {
        if !o.is_indirect() || dict(Some(o.clone())).is_none_or(|d| name(&d, "/FT").as_deref() == Some("/Sig")) {
            continue;
        }
        let Some(d) = dict(Some(p.copy_from_foreign(&o))) else { continue };
        d.set("/Parent", &parent);
        children.push(&d);
    }
    if children.is_empty() {
        return None;
    }
    parent.set("/Kids", children);
    Some(parent.into())
}

fn merge_fonts(p: &QPdf, to: &QPdfDictionary, from: Option<QPdfDictionary>) {
    let Some(from) = from else { return };
    for kind in from.keys() {
        let Some(content) = dict(from.get(&kind)) else { continue };
        if dict(to.get(&kind)).is_none() {
            to.set(&kind, p.new_dictionary());
        }
        let Some(target) = dict(to.get(&kind)) else { continue };
        for n in content.keys().into_iter().filter(|n| !target.has(n)) {
            if let Some(o) = content.get(&n).filter(|o| o.is_indirect()) {
                target.set(&n, p.copy_from_foreign(&o));
            }
        }
    }
}

/// Layers that were hidden in the source file must stay hidden
pub(crate) struct Layers {
    all: QPdfArray,
    off: QPdfArray,
    order: QPdfArray,
}

impl Layers {
    pub(crate) fn copy(p: &QPdf) -> Layers {
        Layers { all: p.new_array(), off: p.new_array(), order: p.new_array() }
    }
    pub(crate) fn add(&self, p: &QPdf, root: &QPdfDictionary) {
        let Some(o) = dict(root.get("/OCProperties")) else { return };
        let all: Vec<_> = array(o.get("/OCGs")).unwrap_or_default().into_iter().filter(|o| o.is_indirect()).collect();
        let d = dict(o.get("/D"));
        let take = |k: &str| array(d.as_ref().and_then(|d| d.get(k))).unwrap_or_default().iter().map(|o| o.get_id()).collect::<HashSet<_>>();
        let (on, off) = (take("/ON"), take("/OFF"));
        let base_off = d.as_ref().and_then(|d| name(d, "/BaseState")).as_deref() == Some("/OFF");
        for g in all {
            let copy = p.copy_from_foreign(&g);
            if off.contains(&g.get_id()) || base_off && !on.contains(&g.get_id()) {
                self.off.push(&copy);
            }
            self.all.push(&copy);
            self.order.push(&copy);
        }
    }
    pub(crate) fn attach(self, p: &QPdf, root: &QPdfDictionary) {
        if self.all.is_empty() {
            return;
        }
        let d = p.new_dictionary_from([("/Order", self.order), ("/OFF", self.off)]);
        root.set("/OCProperties", p.new_dictionary_from([("/OCGs", QPdfObject::from(self.all)), ("/D", d.into())]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn sample(widths: &[i64]) -> Vec<u8> {
        let p = QPdf::empty();
        for l in widths {
            let k = p.new_array_from([0, 0, *l, 400].map(|v| QPdfObject::from(p.new_integer(v))));
            p.add_page(p.new_dictionary_from([("/Type", p.new_name("/Page")), ("/MediaBox", k.into())]).into_indirect(), false).unwrap();
        }
        p.writer().write_to_memory().unwrap()
    }
    fn join(b: Vec<Vec<u8>>) -> Result<Vec<u8>, EngineError> {
        let b: Vec<_> = b.into_iter().map(|data| Part { name: "Résumé".into(), data }).collect();
        merge(&b, &Control { progress: &|_| {}, cancel: &AtomicBool::new(false) })
    }

    #[test]
    fn order_and_bookmarks() {
        let h = join(vec![sample(&[300]), sample(&[310, 311]), sample(&[320])]).unwrap();
        assert_eq!(inspect(&h).unwrap(), (4, false));
        let p = QPdf::read_from_memory(&h).unwrap();
        let l: Vec<_> = p.get_pages().unwrap().iter().map(|h| crate::number_array(h.get("/MediaBox"))[2] as i64).collect();
        assert_eq!(l, [300, 310, 311, 320]);
        let g = dict(p.get_root().unwrap().get("/Outlines")).unwrap();
        assert_eq!(crate::number(&g, "/Count"), Some(3.0));
        assert_eq!(dict(g.get("/First")).unwrap().get("/Title").unwrap().as_string(), "Résumé");
    }

    #[test]
    fn damaged_file_is_refused() {
        assert!(matches!(join(vec![sample(&[300]), b"%PDF-1.4 not a pdf".to_vec()]), Err(EngineError::Damaged(_))));
        assert!(inspect(b"not a pdf").is_err());
    }
}
