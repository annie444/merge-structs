//! Merge two values of the same type into one.
//!
//! Two traits describe how a value absorbs another:
//!
//! - [`Merge`] folds `other` into `self` in place (`&mut self`).
//! - [`MergeOwned`] consumes both values and returns the merged result.
//!
//! Implementations are provided out of the box for [`String`], [`Option`], every
//! std collection, primitives, arrays, slices, and tuples up to 26 elements. The
//! general rule: scalars take `other`, an empty [`String`] is ignored, collections
//! append or merge element-wise, and [`Option`] recurses when both sides are `Some`.
//!
//! ```
//! use merge_structs::{Merge, MergeOwned};
//!
//! let mut a = vec![1, 2];
//! a.merge(&vec![3]);
//! assert_eq!(a, vec![1, 2, 3]);
//!
//! assert_eq!("keep".to_string().merge_into(String::new()), "keep"); // empty is ignored
//! ```
//!
//! # Deriving
//!
//! Enable the `derive` feature to generate impls for your own structs. Each field is
//! merged with its own `Merge` / `MergeOwned` impl:
//!
//! ```
//! use merge_structs::{Merge, MergeOwned};
//!
//! #[derive(Merge, MergeOwned)]
//! struct Config {
//!     name: String,
//!     retries: u32,
//! }
//! ```
//!
//! ## `#[merge(with = "module")]`
//!
//! For a field whose type does not implement the trait — e.g. a foreign type the
//! orphan rule blocks you from `impl`ing — point at a module that hand-rolls the
//! behavior, mirroring serde's `#[serde(with = "...")]`. The module supplies whichever
//! of `merge` / `merge_into` the derive(s) you use require:
//!
//! ```
//! # use merge_structs::{Merge, MergeOwned};
//! mod latest {
//!     use std::time::Instant;
//!     pub fn merge(this: &mut Instant, other: &Instant) { *this = *other; }
//!     pub fn merge_into(_this: Instant, other: Instant) -> Instant { other }
//! }
//!
//! #[derive(Merge, MergeOwned)]
//! struct Timed {
//!     #[merge(with = "latest")]
//!     at: std::time::Instant,
//! }
//! ```
//!
//! ## `#[merge(bound = "...")]`
//!
//! By default the derive bounds every generic type parameter by the derived trait.
//! `bound` *replaces* that generated `where` clause, exactly like `#[serde(bound = "...")]`,
//! so it must list every predicate the impl needs. When deriving both traits, give a
//! bound valid for both (e.g. `"T: Merge + MergeOwned"`):
//!
//! ```ignore
//! #[derive(Merge, MergeOwned)]
//! #[merge(bound = "T: Clone")]
//! struct Wrap<T> {
//!     #[merge(with = "overwrite")]
//!     inner: T,
//! }
//! ```

use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, LinkedList, VecDeque};

#[cfg(feature = "derive")]
pub use merge_structs_derive::{Merge, MergeOwned};

/// Merge `other` into `self`, in place.
///
/// The by-reference form: `self` is mutated to absorb `other`. See the
/// [crate docs](crate) for the per-type merge rules and the derive macro.
pub trait Merge {
    /// Fold `other` into `self`.
    fn merge(&mut self, other: &Self);
}

/// Merge two owned values into one, consuming both.
///
/// The by-value counterpart of [`Merge`]: use it when you own both values and want
/// the merged result back rather than mutating in place.
pub trait MergeOwned {
    /// Consume `self` and `other`, returning their merge.
    fn merge_into(self, other: Self) -> Self;
}

impl Merge for String {
    fn merge(&mut self, other: &Self) {
        if !other.is_empty() {
            *self = other.clone();
        }
    }
}

impl MergeOwned for String {
    fn merge_into(self, other: Self) -> Self {
        if !other.is_empty() { other } else { self }
    }
}

impl<T> Merge for Option<T>
where
    T: Merge + Clone,
{
    fn merge(&mut self, other: &Self) {
        if let Some(other_value) = other {
            if let Some(self_value) = self {
                self_value.merge(other_value);
            } else {
                *self = Some(other_value.clone());
            }
        }
    }
}

impl<T> MergeOwned for Option<T>
where
    T: MergeOwned + Clone,
{
    fn merge_into(self, other: Self) -> Self {
        match (self, other) {
            (Some(self_value), Some(other_value)) => Some(self_value.merge_into(other_value)),
            (None, Some(other_value)) => Some(other_value),
            (Some(self_value), None) => Some(self_value),
            (None, None) => None,
        }
    }
}

impl<T> Merge for Vec<T>
where
    T: Clone,
{
    fn merge(&mut self, other: &Self) {
        self.extend(other.clone());
    }
}

impl<T> MergeOwned for Vec<T>
where
    T: Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }
}

impl<T> Merge for [T]
where
    T: Merge + Clone,
{
    fn merge(&mut self, other: &Self) {
        for (self_item, other_item) in self.iter_mut().zip(other.iter()) {
            self_item.merge(other_item);
        }
    }
}

impl<T, const N: usize> Merge for [T; N]
where
    T: Merge + Clone,
{
    fn merge(&mut self, other: &Self) {
        for (self_item, other_item) in self.iter_mut().zip(other.iter()) {
            self_item.merge(other_item);
        }
    }
}

impl<T, const N: usize> MergeOwned for [T; N]
where
    T: Merge + Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        for (self_item, other_item) in self.iter_mut().zip(other.iter()) {
            self_item.merge(other_item);
        }
        self
    }
}

impl<T> Merge for BinaryHeap<T>
where
    T: Clone + Ord,
{
    fn merge(&mut self, other: &Self) {
        for item in other.iter() {
            self.push(item.clone());
        }
    }
}

impl<T> MergeOwned for BinaryHeap<T>
where
    T: Clone + Ord,
{
    fn merge_into(mut self, other: Self) -> Self {
        for item in other.into_iter() {
            self.push(item);
        }
        self
    }
}

impl<A, B> Merge for HashMap<A, B>
where
    A: std::hash::Hash + Eq + Clone,
    B: Merge + Clone,
{
    fn merge(&mut self, other: &Self) {
        for (key, value) in other {
            if let Some(self_value) = self.get_mut(key) {
                self_value.merge(value);
            } else {
                self.insert(key.clone(), value.clone());
            }
        }
    }
}

impl<A, B> MergeOwned for HashMap<A, B>
where
    A: std::hash::Hash + Eq + Clone,
    B: Merge + Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        for (key, value) in other {
            if let Some(self_value) = self.get_mut(&key) {
                self_value.merge(&value);
            } else {
                self.insert(key, value);
            }
        }
        self
    }
}

impl<A, B> Merge for BTreeMap<A, B>
where
    A: Ord + Clone,
    B: Merge + Clone,
{
    fn merge(&mut self, other: &Self) {
        for (key, value) in other {
            if let Some(self_value) = self.get_mut(key) {
                self_value.merge(value);
            } else {
                self.insert(key.clone(), value.clone());
            }
        }
    }
}

impl<A, B> MergeOwned for BTreeMap<A, B>
where
    A: Ord + Clone,
    B: Merge + Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        for (key, value) in other {
            if let Some(self_value) = self.get_mut(&key) {
                self_value.merge(&value);
            } else {
                self.insert(key, value);
            }
        }
        self
    }
}

impl<T> Merge for HashSet<T>
where
    T: std::hash::Hash + Eq + Clone,
{
    fn merge(&mut self, other: &Self) {
        self.extend(other.clone());
    }
}

impl<T> MergeOwned for HashSet<T>
where
    T: std::hash::Hash + Eq + Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }
}

impl<T> Merge for BTreeSet<T>
where
    T: Ord + Clone,
{
    fn merge(&mut self, other: &Self) {
        self.extend(other.clone());
    }
}

impl<T> MergeOwned for BTreeSet<T>
where
    T: Ord + Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }
}

impl<T> Merge for LinkedList<T>
where
    T: Clone,
{
    fn merge(&mut self, other: &Self) {
        self.extend(other.clone());
    }
}

impl<T> MergeOwned for LinkedList<T>
where
    T: Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }
}

impl<T> Merge for VecDeque<T>
where
    T: Clone,
{
    fn merge(&mut self, other: &Self) {
        self.extend(other.clone());
    }
}

impl<T> MergeOwned for VecDeque<T>
where
    T: Clone,
{
    fn merge_into(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }
}

macro_rules! impl_merge_for_primatives {
    ($($t:ty),*) => {
        $(
            impl Merge for $t {
                fn merge(&mut self, other: &Self) {
                    *self = *other;
                }
            }
            impl MergeOwned for $t {
                fn merge_into(self, other: Self) -> Self {
                    other
                }
            }
        )*
    };
}
impl_merge_for_primatives!(
    u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64, usize, isize, bool, char, &str
);

macro_rules! impl_merge_for_tuples {
    ($($name:ident . $idx:tt),+ $(,)?) => {
        impl<$($name),+> Merge for ($($name,)+)
        where
            $($name: Merge),+
        {
            fn merge(&mut self, other: &Self) {
                $(
                    self.$idx.merge(&other.$idx);
                )+
            }
        }
        impl<$($name),+> MergeOwned for ($($name,)+)
        where
            $($name: MergeOwned),+
        {
            fn merge_into(self, other: Self) -> Self {
            ($(self.$idx.merge_into(other.$idx),)+)
            }
        }
    };
}

impl_merge_for_tuples!(A.0);
impl_merge_for_tuples!(A.0, B.1);
impl_merge_for_tuples!(A.0, B.1, C.2);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4, F.5);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4, F.5, G.6);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10);
impl_merge_for_tuples!(A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18, T.19
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18, T.19, U.20
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18, T.19, U.20, V.21
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18, T.19, U.20, V.21, W.22
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18, T.19, U.20, V.21, W.22, X.23
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18, T.19, U.20, V.21, W.22, X.23, Y.24
);
impl_merge_for_tuples!(
    A.0, B.1, C.2, D.3, E.4, F.5, G.6, H.7, I.8, J.9, K.10, L.11, M.12, N.13, O.14, P.15, Q.16,
    R.17, S.18, T.19, U.20, V.21, W.22, X.23, Y.24, Z.25
);
