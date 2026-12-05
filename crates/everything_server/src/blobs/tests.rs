use super::{ByteRange, parse_range};

#[test]
fn absent_or_malformed_ranges_serve_the_whole_blob() {
    for range in [
        None,
        Some(""),
        Some("bytes"),
        Some("bytes="),
        Some("bytes=-"),
        Some("items=0-1"),
        Some("bytes=a-b"),
        Some("bytes=0-1,3-4"),
        Some("bytes=0-1, 3-4"),
        Some("bytes=5-2"),
        Some("bytes=1-2-3"),
    ] {
        assert_eq!(parse_range(range, 10), ByteRange::Full, "{range:?}");
    }
}

#[test]
fn open_ranges_run_to_the_end() {
    assert_eq!(
        parse_range(Some("bytes=0-"), 10),
        ByteRange::Partial { start: 0, end: 9 }
    );
    assert_eq!(
        parse_range(Some("bytes=2-"), 10),
        ByteRange::Partial { start: 2, end: 9 }
    );
}

#[test]
fn closed_ranges_are_clamped_to_the_end() {
    assert_eq!(
        parse_range(Some("bytes=0-2"), 10),
        ByteRange::Partial { start: 0, end: 2 }
    );
    assert_eq!(
        parse_range(Some("bytes=7-100"), 10),
        ByteRange::Partial { start: 7, end: 9 }
    );
    assert_eq!(
        parse_range(Some("bytes=9-9"), 10),
        ByteRange::Partial { start: 9, end: 9 }
    );
}

#[test]
fn suffix_ranges_take_the_last_bytes() {
    assert_eq!(
        parse_range(Some("bytes=-3"), 10),
        ByteRange::Partial { start: 7, end: 9 }
    );
    assert_eq!(
        parse_range(Some("bytes=-100"), 10),
        ByteRange::Partial { start: 0, end: 9 }
    );
}

#[test]
fn ranges_beyond_the_blob_are_unsatisfiable() {
    assert_eq!(parse_range(Some("bytes=10-"), 10), ByteRange::Unsatisfiable);
    assert_eq!(
        parse_range(Some("bytes=10-20"), 10),
        ByteRange::Unsatisfiable
    );
    assert_eq!(parse_range(Some("bytes=-0"), 10), ByteRange::Unsatisfiable);
    assert_eq!(parse_range(Some("bytes=0-"), 0), ByteRange::Unsatisfiable);
    assert_eq!(parse_range(Some("bytes=-1"), 0), ByteRange::Unsatisfiable);
}

#[test]
fn surrounding_whitespace_is_ignored() {
    assert_eq!(
        parse_range(Some(" bytes=0-2 "), 10),
        ByteRange::Partial { start: 0, end: 2 }
    );
}
