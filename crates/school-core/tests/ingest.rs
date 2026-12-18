use school_core::ingest::extract;
use std::path::Path;

#[test]
fn arabic_without_bookmarks_preserves_logical_order() {
    let book = extract(Path::new("tests/fixtures/arabic.pdf")).unwrap();
    assert_eq!(book.pages.len(), 3);
    assert!(book.pages[0].contains("اختارت مريم كتابا من الرف."));
    assert!(book.pages[1].contains("قرأت مريم الكتاب مع سامي."));
    assert_eq!(book.structure.0.len(), 2);
    let chapter = &book.structure.0[0];
    assert_eq!(chapter.title, "الفصل الأول: المكتبة");
    assert_eq!((chapter.page_start, chapter.page_end), (1, 2));
    assert_eq!(chapter.children.len(), 2);
    assert_eq!(chapter.children[0].page_end, 1);
    assert_eq!(chapter.children[1].title, "١-٢ القراءة معا");
    assert_eq!(book.structure.0[1].page_start, 3);
}

#[test]
fn english_bookmarks_define_nested_ranges() {
    let book = extract(Path::new("tests/fixtures/english.pdf")).unwrap();
    assert_eq!(book.pages.len(), 3);
    assert!(book.pages[1].contains("Maya opened the book and read with Sami."));
    assert_eq!(book.structure.0.len(), 2);
    let first = &book.structure.0[0];
    assert_eq!(first.title, "The library");
    assert_eq!(first.page_end, 2);
    assert_eq!(first.children[1].title, "Reading together");
    assert_eq!(first.children[1].page_start, 2);
    assert_eq!(book.structure.0[1].children[0].page_end, 3);
}
