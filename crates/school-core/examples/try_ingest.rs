fn main() {
    let p = std::env::args().nth(1).unwrap();
    let b = school_core::ingest::extract(std::path::Path::new(&p)).expect("extract");
    std::fs::create_dir_all("/tmp/ex/pages").unwrap();
    for (i, t) in b.pages.iter().enumerate() { std::fs::write(format!("/tmp/ex/pages/{:04}.txt", i+1), t).unwrap(); }
    std::fs::write("/tmp/ex/book-structure.json", serde_json::to_string_pretty(&b.structure).unwrap()).unwrap();
}
