use common_macros::Constructors;

#[test]
fn test_enum() {
    #[derive(Debug, Clone, PartialEq, Eq, Constructors)]
    enum Test {
        Empty,
        One(String),
        Multi(i32, String, ()),
    }
    assert_eq!(Test::Empty, Test::empty());
    assert_eq!(Test::One("one".to_string()), Test::one("one"));
    assert_eq!(
        Test::Multi(1, "test".to_string(), ()),
        Test::multi(1, "test", ())
    );
}
