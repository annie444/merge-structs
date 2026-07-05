//! Integration tests for the `Merge` / `MergeOwned` derives.
//!
//! These live in `tests/` (a separate crate that links `merge_structs` as an external
//! dependency) because the derives expand to `impl merge_structs::...`, which cannot
//! resolve inside the `merge_structs` crate itself. Derives are referenced by full
//! path so the derive macros don't clash with the same-named traits.

use merge_structs::{Merge, MergeOwned};
use std::collections::HashMap;

// 1. Named struct: primitive overwrite + String "keep if other empty" semantics.
#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
struct Basic {
    id: i32,
    name: String,
}

#[test]
fn named_merge_takes_other_but_keeps_empty_string() {
    let mut a = Basic {
        id: 1,
        name: "old".into(),
    };
    a.merge(&Basic {
        id: 2,
        name: "new".into(),
    });
    assert_eq!(
        a,
        Basic {
            id: 2,
            name: "new".into()
        }
    );

    // Empty `other` string is kept (String::merge only overwrites when non-empty).
    let mut b = Basic {
        id: 1,
        name: "keep".into(),
    };
    b.merge(&Basic {
        id: 9,
        name: String::new(),
    });
    assert_eq!(
        b,
        Basic {
            id: 9,
            name: "keep".into()
        }
    );
}

#[test]
fn named_merge_into_matches_merge() {
    let out = Basic {
        id: 1,
        name: "old".into(),
    }
    .merge_into(Basic {
        id: 2,
        name: "new".into(),
    });
    assert_eq!(
        out,
        Basic {
            id: 2,
            name: "new".into()
        }
    );

    let kept = Basic {
        id: 1,
        name: "keep".into(),
    }
    .merge_into(Basic {
        id: 9,
        name: String::new(),
    });
    assert_eq!(
        kept,
        Basic {
            id: 9,
            name: "keep".into()
        }
    );
}

// 2. Collection fields: dispatch through Option / Vec / HashMap impls via the derive.
#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
struct Collections {
    maybe: Option<String>,
    list: Vec<i32>,
    map: HashMap<String, i32>,
}

#[test]
fn collections_merge_appends_and_unions() {
    let mut a = Collections {
        maybe: None,
        list: vec![1, 2],
        map: HashMap::from([("a".into(), 1)]),
    };
    a.merge(&Collections {
        maybe: Some("filled".into()),
        list: vec![3],
        map: HashMap::from([("b".into(), 2)]),
    });

    assert_eq!(a.maybe, Some("filled".into())); // None <- Some
    assert_eq!(a.list, vec![1, 2, 3]); // Vec appends
    assert_eq!(a.map, HashMap::from([("a".into(), 1), ("b".into(), 2)])); // keys union
}

#[test]
fn collections_merge_into_appends_and_unions() {
    let out = Collections {
        maybe: None,
        list: vec![1],
        map: HashMap::from([("a".into(), 1)]),
    }
    .merge_into(Collections {
        maybe: Some("filled".into()),
        list: vec![2, 3],
        map: HashMap::from([("b".into(), 2)]),
    });

    assert_eq!(out.maybe, Some("filled".into()));
    assert_eq!(out.list, vec![1, 2, 3]);
    assert_eq!(out.map, HashMap::from([("a".into(), 1), ("b".into(), 2)]));
}

// 3. Nested derived struct: a field whose type also derives, proving recursion.
#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
struct Outer {
    tag: String,
    inner: Basic,
}

#[test]
fn nested_derive_recurses() {
    let mut a = Outer {
        tag: "t".into(),
        inner: Basic {
            id: 1,
            name: "old".into(),
        },
    };
    a.merge(&Outer {
        tag: String::new(), // empty -> keep "t"
        inner: Basic {
            id: 2,
            name: "new".into(),
        },
    });
    assert_eq!(
        a,
        Outer {
            tag: "t".into(),
            inner: Basic {
                id: 2,
                name: "new".into()
            }
        }
    );
}

// 4. Tuple struct: exercises Member::Unnamed and `Self { 0: .. }` reconstruction.
#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
struct Pair(i32, String);

#[test]
fn tuple_struct_merges_by_position() {
    let mut a = Pair(1, "old".into());
    a.merge(&Pair(2, "new".into()));
    assert_eq!(a, Pair(2, "new".into()));

    let out = Pair(1, "old".into()).merge_into(Pair(2, "new".into()));
    assert_eq!(out, Pair(2, "new".into()));
}

// 5. Unit struct: empty member list -> no-op merge / `Self {}` reconstruction.
#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
struct Marker;

#[test]
fn unit_struct_is_noop() {
    let mut a = Marker;
    a.merge(&Marker);
    assert_eq!(a, Marker);
    assert_eq!(Marker.merge_into(Marker), Marker);
}

// 6. Generic struct: proves the emitted `T: Merge` / `T: MergeOwned` bounds work.
#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
struct Wrapper<T> {
    value: T,
}

#[test]
fn generic_struct_merges_inner() {
    let mut a = Wrapper {
        value: "old".to_string(),
    };
    a.merge(&Wrapper {
        value: "new".to_string(),
    });
    assert_eq!(
        a,
        Wrapper {
            value: "new".to_string()
        }
    );

    let out = Wrapper { value: 1i32 }.merge_into(Wrapper { value: 2i32 });
    assert_eq!(out, Wrapper { value: 2 });
}

// A type that deliberately does NOT implement Merge/MergeOwned, standing in for a
// foreign type the orphan rule would block us from impl'ing the traits on.
#[derive(Debug, PartialEq, Clone)]
struct NoMerge(u64);

// 7. `#[merge(with = "...")]`: hand-roll merging for a non-`Merge` field.
mod keep_max {
    use super::NoMerge;
    pub fn merge(this: &mut NoMerge, other: &NoMerge) {
        if other.0 > this.0 {
            this.0 = other.0;
        }
    }
    pub fn merge_into(this: NoMerge, other: NoMerge) -> NoMerge {
        NoMerge(this.0.max(other.0))
    }
}

#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
struct HasForeign {
    name: String,
    #[merge(with = "keep_max")]
    score: NoMerge,
}

#[test]
fn with_attribute_uses_custom_fns() {
    // `score` has no Merge impl — this only compiles because `with` bypasses the trait.
    let mut a = HasForeign {
        name: "old".into(),
        score: NoMerge(5),
    };
    a.merge(&HasForeign {
        name: "new".into(),
        score: NoMerge(3), // smaller -> keep_max keeps 5
    });
    assert_eq!(
        a,
        HasForeign {
            name: "new".into(),
            score: NoMerge(5)
        }
    );

    let out = HasForeign {
        name: "old".into(),
        score: NoMerge(1),
    }
    .merge_into(HasForeign {
        name: "new".into(),
        score: NoMerge(9),
    });
    assert_eq!(
        out,
        HasForeign {
            name: "new".into(),
            score: NoMerge(9)
        }
    );
}

// 8. `#[merge(bound = "...")]`: override the default `T: Merge` param bound. Reusing
// `NoMerge` (Clone but not Merge) as the type argument means the default bound would
// reject `Wrap<NoMerge>` — so this only compiles because `bound` replaced it.
mod overwrite {
    pub fn merge<T: Clone>(this: &mut T, other: &T) {
        *this = other.clone();
    }
    pub fn merge_into<T>(_this: T, other: T) -> T {
        other
    }
}

#[derive(Debug, PartialEq, merge_structs_derive::Merge, merge_structs_derive::MergeOwned)]
#[merge(bound = "T: Clone")]
struct Wrap<T> {
    #[merge(with = "overwrite")]
    inner: T,
}

#[test]
fn bound_overrides_default_param_bounds() {
    let mut a = Wrap { inner: NoMerge(1) };
    a.merge(&Wrap { inner: NoMerge(2) });
    assert_eq!(a, Wrap { inner: NoMerge(2) });

    let out = Wrap { inner: NoMerge(1) }.merge_into(Wrap { inner: NoMerge(2) });
    assert_eq!(out, Wrap { inner: NoMerge(2) });
}
