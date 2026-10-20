use valo::FontCollection;

pub(crate) fn fonts() -> FontCollection {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts");
    let mut c = FontCollection::new();
    let latin = c
        .register(
            "DejaVuSans",
            std::fs::read(format!("{dir}/DejaVuSans.ttf")).unwrap(),
        )
        .unwrap();
    c.add_fallback(latin);
    c
}
