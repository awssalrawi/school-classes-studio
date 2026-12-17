mod common;

use std::{fs, io::ErrorKind};

use school_core::{
    domain::BranchKind,
    storage::{LocalStorage, OutputKey, PutSource, Storage},
};

#[test]
fn builds_stable_output_keys_from_class_coordinates() {
    let mut key = OutputKey {
        grade: 5,
        branch: BranchKind::Scientific,
        class: "physics",
        chapter: 1,
        part: 3,
        item: 7,
    };
    assert_eq!(
        key.file("video.mp4").unwrap(),
        "outputs/g5/scientific/physics/ch01/p03/item-0007/video.mp4"
    );
    assert!(key.file("../video.mp4").is_err());
    key.grade = 3;
    assert!(key.file("video.mp4").is_err());
    key.branch = BranchKind::General;
    key.item = 12345;
    assert_eq!(
        key.file("thumb.jpg").unwrap(),
        "outputs/g3/general/physics/ch01/p03/item-12345/thumb.jpg"
    );
    key.class = "a/b";
    assert!(key.file("video.mp4").is_err());
}

#[test]
fn stores_bytes_and_paths_and_lists_by_prefix() {
    let dir = common::scratch();
    let root = dir.path().join("nested/storage");
    let store = LocalStorage::new(&root).unwrap();
    let source = dir.path().join("source");
    fs::write(&source, [0, 255, 2]).unwrap();
    let key = "books/1/b.pdf";
    store.put(key, PutSource::Path(&source)).unwrap();
    assert_eq!(store.get(key).unwrap(), [0, 255, 2]);
    store.put("books/1/a.pdf", PutSource::Bytes(b"a")).unwrap();
    store.put("books/10/a.pdf", PutSource::Bytes(b"b")).unwrap();
    store
        .put("outputs/g1/test", PutSource::Bytes(b"c"))
        .unwrap();
    assert_eq!(store.list("books/1/").unwrap(), ["books/1/a.pdf", key]);
    assert_eq!(store.list("books/1/a").unwrap(), ["books/1/a.pdf"]);
    assert_eq!(store.list("books/1").unwrap().len(), 3);
    assert_eq!(store.list("").unwrap().len(), 4);
    assert!(store.list("missing/").unwrap().is_empty());

    store.put(key, PutSource::Bytes(b"replacement")).unwrap();
    fs::remove_file(&source).unwrap();
    assert!(store.put(key, PutSource::Path(&source)).is_err());
    assert_eq!(store.get(key).unwrap(), b"replacement");
    assert_eq!(
        store.url("books/1/a #?%.pdf").unwrap(),
        "/media/books/1/a%20%23%3F%25.pdf"
    );
    store.delete(key).unwrap();
    assert_eq!(store.get(key).unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(store.list("").unwrap().len(), 3);
}

#[test]
fn private_files_and_invalid_keys_are_never_objects() {
    let dir = common::scratch();
    let store = LocalStorage::new(dir.path()).unwrap();
    fs::write(dir.path().join("school.db"), b"private").unwrap();
    fs::create_dir(dir.path().join("work")).unwrap();
    fs::write(dir.path().join("work/test"), b"private").unwrap();
    for key in [
        "",
        "/absolute",
        "../escape",
        "./object",
        "books//test",
        "books/..",
        "C:\\data",
        "books/../file",
        "school.db",
        "SCHOOL.DB-wal",
        "work/test",
    ] {
        assert!(store.put(key, PutSource::Bytes(b"x")).is_err(), "{key}");
        assert!(store.get(key).is_err());
        assert!(store.url(key).is_err());
        assert!(store.delete(key).is_err());
    }
    assert!(store.list("../").is_err());
    assert!(store.list("").unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn symlinks_cannot_expose_or_overwrite_other_files() {
    use std::os::unix::fs::symlink;
    let dir = common::scratch();
    let root = dir.path().join("storage");
    let store = LocalStorage::new(&root).unwrap();
    fs::write(dir.path().join("private"), b"original").unwrap();
    symlink(dir.path(), root.join("out")).unwrap();
    symlink("../private", root.join("alias")).unwrap();
    for key in ["out/private", "alias"] {
        assert!(store.get(key).is_err());
        assert!(store.put(key, PutSource::Bytes(b"new")).is_err());
        assert!(store.delete(key).is_err());
    }
    assert!(store.list("").unwrap().is_empty());
    assert_eq!(fs::read(dir.path().join("private")).unwrap(), b"original");
}

#[cfg(feature = "s3")]
#[test]
fn s3_is_an_explicit_stub() {
    use school_core::storage::S3Storage;
    let store: &dyn Storage = &S3Storage;
    assert_eq!(store.list("").unwrap_err().kind(), ErrorKind::Unsupported);
}
