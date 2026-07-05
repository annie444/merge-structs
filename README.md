# merge-structs

Merge two values of the same type into one.

Two traits describe how a value absorbs another:

- **`Merge`** — folds `other` into `self` in place (`fn merge(&mut self, other: &Self)`).
- **`MergeOwned`** — consumes both and returns the result (`fn merge_into(self, other: Self) -> Self`).

Impls ship for `String`, `Option`, every std collection, primitives, arrays, slices,
and tuples up to 26 elements. The rule of thumb: scalars take `other`, an empty
`String` is ignored, collections append or merge element-wise, and `Option` recurses
when both sides are `Some`.

```rust
use merge_structs::{Merge, MergeOwned};

let mut a = vec![1, 2];
a.merge(&vec![3]);
assert_eq!(a, vec![1, 2, 3]);

assert_eq!("keep".to_string().merge_into(String::new()), "keep"); // empty is ignored
```

## Deriving

Enable the `derive` feature: (enabled by default)

```toml
[dependencies]
merge-structs = { version = "0.1", features = ["derive"] }
```

Each field is merged with its own `Merge` / `MergeOwned` impl:

```rust
use merge_structs::{Merge, MergeOwned};

#[derive(Merge, MergeOwned)]
struct Config {
    name: String,
    retries: u32,
}
```

Works on named, tuple, and unit structs, and on generic structs (each type parameter
is bounded by the derived trait).

### `#[merge(with = "module")]`

For a field whose type can't implement the trait — e.g. a foreign type blocked by the
orphan rule — point at a module that hand-rolls it, mirroring serde's
`#[serde(with = "...")]`. Supply whichever function the derive(s) you use need:

```rust
mod latest {
    use std::time::Instant;
    pub fn merge(this: &mut Instant, other: &Instant) { *this = *other; }
    pub fn merge_into(_this: Instant, other: Instant) -> Instant { other }
}

#[derive(Merge, MergeOwned)]
struct Timed {
    #[merge(with = "latest")]
    at: std::time::Instant,
}
```

### `#[merge(bound = "...")]`

Override the generated `where` clause, like `#[serde(bound = "...")]`. It _replaces_
the default per-parameter bounds, so list every predicate the impl needs. When deriving
both traits, give a bound valid for both:

```rust
#[derive(Merge, MergeOwned)]
#[merge(bound = "T: Clone")]
struct Wrap<T> {
    #[merge(with = "overwrite")]
    inner: T,
}
```

## License

MIT OR Apache-2.0.
