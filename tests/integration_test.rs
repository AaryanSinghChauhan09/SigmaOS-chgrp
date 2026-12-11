use pretty_assertions::assert_eq;
use sigmaos_chgrp::parse_group;

#[test]
fn parses_group() {
    assert_eq!(parse_group("root"), Some(0));
    assert_eq!(parse_group(":root"), Some(0));
    assert_eq!(parse_group(""), None);
}
