//! Takes pages out of a PDF. Page content is copied as it is. Nothing of the pages that were left out may stay
//! behind in the copy, because people split a PDF to share only a part of it.
use crate::merge::{link, named_targets, resolve, walk_outline, Layers};
use crate::{array, content, damaged, dict, inherited, name, save_mode, Control, EngineError};
use qpdf::{QPdf, QPdfDictionary, QPdfObject, QPdfObjectLike, QPdfObjectType as Kind};
use std::collections::HashSet;
use std::sync::atomic::Ordering::Relaxed;

type Ids = HashSet<u32>;

/// `pages` counts from 0; the copy has them in this order
pub fn extract(b: &[u8], pages: &[usize], k: &Control) -> Result<Vec<u8>, EngineError> {
    let source = QPdf::read_from_memory(b).map_err(damaged)?;
    let source_root = source.get_root().ok_or(EngineError::Damaged("root".into()))?;
    let all = source.get_pages().map_err(damaged)?;
    let picked: Vec<_> = pages.iter().filter_map(|i| all.get(*i)).collect();
    if picked.is_empty() {
        return Err(EngineError::Damaged("no pages".into()));
    }
    let kept: Ids = picked.iter().map(|h| h.get_id()).collect();
    let targets = named_targets(&source_root);
    let mut widgets = Ids::new();
    for h in &picked {
        for a in array(h.get("/Annots")).unwrap_or_default().into_iter().filter_map(|a| dict(Some(a))) {
            resolve(&a, &targets);
            if target(&a).is_some_and(|t| !kept.contains(&t)) {
                a.remove("/Dest");
                a.remove("/A");
            }
            widgets.insert(a.get_id());
        }
        for x in ["/StructParents", "/Thumb", "/PieceInfo", "/B"] {
            h.remove(x);
        }
        drop_unused_images(&source, h);
    }
    let form = dict(source_root.get("/AcroForm"));
    let fields: Vec<_> = form.as_ref().and_then(|f| array(f.get("/Fields"))).unwrap_or_default().into_iter().filter(|o| keep_field(o, &widgets, 0)).collect();
    let outline = dict(source_root.get("/Outlines")).filter(|g| {
        walk_outline(g, &targets);
        keep_bookmarks(&source, g, &kept, &mut Ids::new(), 0)
    });
    (k.progress)(0.3);

    let result = QPdf::empty();
    let root = result.get_root().ok_or(EngineError::Damaged("empty document".into()))?;
    for h in &picked {
        if k.cancel.load(Relaxed) {
            return Err(EngineError::Cancelled);
        }
        result.add_page(h, false).map_err(damaged)?;
    }
    if let Some(g) = outline {
        root.set("/Outlines", result.copy_from_foreign(&g));
    }
    if let Some(f) = form.filter(|_| !fields.is_empty()) {
        let copy = result.new_dictionary_from([("/Fields", result.new_array_from(fields.iter().map(|o| result.copy_from_foreign(o))))]);
        for x in ["/DR", "/DA", "/Q", "/NeedAppearances"] {
            if let Some(o) = f.get(x) {
                copy.set(x, result.copy_from_foreign(&o));
            }
        }
        root.set("/AcroForm", copy.into_indirect());
    }
    let layers = Layers::copy(&result);
    layers.add(&result, &source_root);
    layers.attach(&result, &root);
    (k.progress)(0.7);
    let version = Some(source.get_pdf_version()).filter(|v| v.len() == 3 && v.as_str() > "1.5").unwrap_or("1.5".into());
    let r = result.writer().compress_streams(true).object_stream_mode(save_mode(b)).minimum_pdf_version(&version).write_to_memory().map_err(damaged);
    (k.progress)(1.0);
    r
}

/// The page that a link or bookmark goes to
fn target(d: &QPdfDictionary) -> Option<u32> {
    let action = dict(d.get("/A")).filter(|a| name(a, "/S").as_deref() == Some("/GoTo"));
    let o = array(d.get("/Dest").or(action.and_then(|a| a.get("/D"))))?;
    o.first().filter(|o| o.is_indirect()).map(|o| o.get_id())
}

/// Pages often share one list of images. Without this the copy would carry the images of every other page.
fn drop_unused_images(p: &QPdf, page: &QPdfDictionary) -> Option<()> {
    let resources = dict(inherited(page, "/Resources"))?;
    let images = dict(resources.get("/XObject"))?;
    let content = page.get_page_content_data().ok()?;
    let used: HashSet<String> = content::read(&content, [1., 0., 0., 1.]).placements.into_iter().map(|b| b.name).collect();
    // Old files may draw through the list of the page from inside a form or font; then everything stays
    let own_list = |o: Option<QPdfObject>| match o {
        Some(o) if o.get_type() == Kind::Stream => {
            let d = qpdf::QPdfStream::from(o).get_dictionary();
            name(&d, "/Subtype").as_deref() != Some("/Form") || d.has("/Resources")
        }
        _ => false,
    };
    if !used.iter().all(|n| own_list(images.get(n))) {
        return None;
    }
    if let Some(f) = dict(resources.get("/Font")) {
        if f.keys().iter().filter_map(|n| dict(f.get(n))).any(|d| name(&d, "/Subtype").as_deref() == Some("/Type3") && !d.has("/Resources")) {
            return None;
        }
    }
    let copy = |d: &QPdfDictionary, keep: &dyn Fn(&String) -> bool| p.new_dictionary_from(d.keys().into_iter().filter(|n| keep(n)).filter_map(|n| d.get(&n).map(|o| (n, o))));
    let list = copy(&resources, &|n| n != "/XObject");
    list.set("/XObject", copy(&images, &|n| used.contains(n)));
    page.set("/Resources", list);
    Some(())
}

/// Keep only the parts of a form field that are on the chosen pages. Signatures are no longer valid in a copy.
fn keep_field(o: &QPdfObject, widgets: &Ids, depth: u8) -> bool {
    let Some(d) = dict(Some(o.clone())).filter(|_| o.is_indirect() && depth < 50) else { return false };
    let signature = name(&d, "/FT").as_deref() == Some("/Sig");
    match array(d.get("/Kids")) {
        None => widgets.contains(&d.get_id()) && !signature,
        Some(kids) => {
            let v: Vec<_> = kids.into_iter().filter(|o| keep_field(o, widgets, depth + 1)).collect();
            let any = !v.is_empty();
            d.set("/Kids", o.owner().new_array_from(v));
            any && !signature
        }
    }
}

/// Keep bookmarks to the chosen pages, and the chapters above them
fn keep_bookmarks(p: &QPdf, parent: &QPdfDictionary, kept: &Ids, seen: &mut Ids, depth: u8) -> bool {
    let (mut v, mut current) = (vec![], dict(parent.get("/First")));
    while let Some(d) = current.filter(|d| depth < 50 && seen.len() < 100_000 && seen.insert(d.get_id())) {
        current = dict(d.get("/Next"));
        let inside = keep_bookmarks(p, &d, kept, seen, depth + 1);
        let here = target(&d).is_some_and(|t| kept.contains(&t));
        if !here {
            d.remove("/Dest");
            d.remove("/A");
        }
        if here || inside {
            v.push(d);
        }
    }
    for d in &v {
        d.remove("/Prev");
        d.remove("/Next");
    }
    for x in ["/First", "/Last", "/Count"] {
        parent.remove(x);
    }
    link(p, parent, &v);
    if depth > 0 && !v.is_empty() {
        parent.set("/Count", p.new_integer(-(v.len() as i64))); // closed until clicked
    }
    !v.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn take(b: &[u8], pages: &[usize]) -> Result<Vec<u8>, EngineError> {
        extract(b, pages, &Control { progress: &|_| {}, cancel: &AtomicBool::new(false) })
    }

    /// Three pages that share one image list; page 1 links to pages 2 and 3, and each page has a bookmark and a field
    fn sample() -> Vec<u8> {
        let p = QPdf::empty();
        let images = p.new_dictionary();
        let pages: Vec<QPdfDictionary> = (0..3).map(|i| p.new_dictionary_from([("/Type", p.new_name("/Page")), ("/MediaBox", p.new_array_from([0, 0, 300 + i, 400].map(|v| QPdfObject::from(p.new_integer(v)))).into())]).into_indirect().into()).collect();
        let fields = p.new_array();
        let marks: Vec<QPdfDictionary> = (0..3).map(|_| p.new_dictionary().into_indirect().into()).collect();
        for (i, h) in pages.iter().enumerate() {
            let g = p.new_stream(format!("SECRET{i}"));
            g.get_dictionary().set("/Subtype", p.new_name("/Image"));
            images.set(&format!("/I{i}"), g.into_indirect());
            let content = p.new_stream(format!("q 9 0 0 9 0 0 cm /I{i} Do Q"));
            h.set("/Contents", content.into_indirect());
            let w: QPdfDictionary = p.new_dictionary_from([("/Subtype", p.new_name("/Widget")), ("/FT", p.new_name("/Tx")), ("/T", p.new_utf8_string(&format!("FIELD{i}"))), ("/V", p.new_utf8_string(&format!("VALUE{i}")))]).into_indirect().into();
            fields.push(&w);
            let annots = p.new_array_from([QPdfObject::from(w)]);
            if i == 0 {
                for t in &pages[1..] {
                    annots.push(p.new_dictionary_from([("/Subtype", p.new_name("/Link")), ("/Dest", p.new_array_from([t.as_object().clone(), p.new_name("/Fit")]).into())]).into_indirect());
                }
            }
            h.set("/Annots", annots);
            marks[i].set("/Title", p.new_utf8_string(&format!("MARK{i}")));
            marks[i].set("/Dest", p.new_array_from([h.as_object().clone(), p.new_name("/Fit")]));
        }
        let list = p.new_dictionary_from([("/XObject", images)]).into_indirect();
        for h in &pages {
            h.set("/Resources", &list);
            p.add_page(h, false).unwrap();
        }
        let root = p.get_root().unwrap();
        let outline: QPdfDictionary = p.new_dictionary().into_indirect().into();
        link(&p, &outline, &marks);
        root.set("/Outlines", outline);
        root.set("/AcroForm", p.new_dictionary_from([("/Fields", fields)]));
        p.writer().write_to_memory().unwrap()
    }

    #[test]
    fn nothing_of_other_pages_stays_behind() {
        let h = take(&sample(), &[0, 2]).unwrap();
        let p = QPdf::read_from_memory(&h).unwrap();
        let plain = p.writer().compress_streams(false).object_stream_mode(qpdf::ObjectStreamMode::Disable).write_to_memory().unwrap();
        let has = |t: &str| plain.windows(t.len()).any(|w| w == t.as_bytes());
        for t in ["SECRET", "FIELD", "VALUE", "MARK"] {
            assert!(has(&format!("{t}0")) && has(&format!("{t}2")), "{t} lost");
            assert!(!has(&format!("{t}1")), "{t} of a page that was left out");
        }
        assert_eq!(p.get_pages().unwrap().iter().map(|h| crate::number_array(h.get("/MediaBox"))[2] as i64).collect::<Vec<_>>(), [300, 302]);
        let links = array(p.get_pages().unwrap()[0].get("/Annots")).unwrap();
        assert!(dict(Some(links[1].clone())).unwrap().get("/Dest").is_none());
        assert!(target(&dict(Some(links[2].clone())).unwrap()).is_some());
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(take(b"not a pdf", &[0]).is_err());
        assert!(take(&sample(), &[7]).is_err());
    }
}
