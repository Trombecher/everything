#[test]
fn str_is_blob_file_name() {
    assert!(super::str_is_blob_file_name(
        "a13dcdbf7c8ac2ae027229b3ea8079544b95182fe59f3c475adf80f6e73cb6ef",
        0xa1,
        0x3d,
    ));

    assert!(super::str_is_blob_file_name(
        "cfce97789171d7493228a2544a7e349fcd0fd60697f67f715f2d2d84e4cc5849",
        0xcf,
        0xce,
    ));

    // wrong 2nd dir
    assert!(!super::str_is_blob_file_name(
        "cfce97789171d7493228a2544a7e349fcd0fd60697f67f715f2d2d84e4cc5849",
        0xcf,
        0xc1,
    ));

    // wrong 1st dir
    assert!(!super::str_is_blob_file_name(
        "cfce97789171d7493228a2544a7e349fcd0fd60697f67f715f2d2d84e4cc5849",
        0xcc,
        0xce,
    ));

    // upper hex
    assert!(!super::str_is_blob_file_name(
        "cfce97789171d7493228a2544a7e349fcd0fd60697f67f715f2d2d84e4cC5849",
        0xcf,
        0xce,
    ));

    // wrong length
    assert!(!super::str_is_blob_file_name("aaaa", 0xaa, 0xaa,));
}
