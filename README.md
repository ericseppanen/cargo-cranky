# cargo-cranky

This is a tool that calls `clippy` with your favorite lints enabled.

"Wait, doesn't Cargo already know how to do that?" Yes. It didn't have that ability in 2022 when I created `cargo-cranky`. Nowadays most people just enable extra lints in `Cargo.toml` (documentation [here][cargo-lints]).

In some cases using `Cargo.toml` to enable extra lints can still be a little painful: for example, if you have lots of little crates in separate Cargo workspaces.

`cargo-cranky` is just a wrapper around `cargo clippy`; it examines your `Cranky.toml` config file, and constructs the necessary `cargo clippy` command line. Most arguments are passed through to clippy, so it should work from every context where clippy works (IDEs, CI scripts, etc).

# Example

If `Cranky.toml` contains this:

```toml
warn = [
  "clippy::empty_structs_with_brackets",
  "clippy::cast_possible_truncation",
]
```

and I run `cargo cranky`, I get those extra warnings:
```txt
warning: found empty brackets on struct declaration
 --> src/lib.rs:1:16
  |
1 | pub struct Unit {}
  |                ^^^
```

```txt
warning: casting `u64` to `u8` may truncate the value
 --> src/lib.rs:4:5
  |
4 |     x as u8
  |     ^^^^^^^
```

This is exactly the same as manually running `cargo clippy` with the extra parameters `--warn clippy::empty_structs_with_brackets` and `--warn clippy::cast_possible_truncation`.

You may find some useful clippy lints for your project in the [clippy documentation][clippy-docs]. I recommend browsing the "pedantic" and "restriction" groups.

### Installing

`cargo install cargo-cranky`

### Configuration

Create a file called `Cranky.toml` at the top of your project tree (or any parent directory). The file can contain keys `allow`, `warn`, `deny`, or `forbid` that contain an array of clippy lint names.

Example:
```toml
deny = [
  # My crate should never need unsafe code.
  "unsafe_code",
]

warn = [
  "clippy::empty_structs_with_brackets",
  "clippy::cast_possible_truncation",
]

allow = [
  "clippy::double_comparisons",
]
```

Note: in the case of overlap, `allow` will always override `warn`, which in turn will always override `deny`, which will override `forbid`. The order of these fields in `Cranky.toml` has no effect.

### Advanced Configuration

If you want to override lints in a specific order, you can do so with an array-of-lists as follows:
```toml
[[lints]]
allow = [ "clippy::suspicious" ]

[[lints]]
warn = [ "clippy::await_holding_lock" ]
```

This is equivalent to running `cargo clippy -- -Aclippy::suspicious -Wclippy::await_holding_lock`.

### Multiple config files

You can also inherit lint configuration from another config file, so that you can have one global set of lints, and some subprojects that fine-tune the lint configuration.

If you add `inherit = true` to `Cranky.toml`, the search for additional files will continue until it finds another "parent" configuration. The parent lints will be applied first, and the child lints will be applied later (so they can override any parent lint levels).

If you add `inherit_path = "some_path/Cranky.toml`, the parent configuration will be loaded from that exact path, and the directory hierarchy will not be searched any further.

### FAQ

**Can I specify non-clippy lints?**

Rustc lints can be enabled in `Cranky.toml`. Try for example `unsafe_code` or `missing_docs`.

Lints from other tools (like cargo or rustdoc) can't be used with cargo-cranky at this time.

Note: Clippy lints should be specified using the long syntax, e.g. `clippy::some_lint_name`. Clippy will issue a warning if the prefix is missing.

**Does it work with vscode or zed?**

In vscode, type `cranky` into the "Check On Save: Command" setting, or drop this into `settings.json`:
```json
{
    "rust-analyzer.check.command": "cranky"
}
```

Set it back to "check" (or "clippy") to return to the previous behavior.

In Zed, the syntax is similar:
```json
{
  "lsp": {
    "rust-analyzer": {
      "initialization_options": {
        "check": {
          "command": "cranky"
        }
      }
    }
  }
}
```


**Is this reckless or non-idiomatic?**

That depends on how you use it. If your goal is to enforce a non-idiomatic coding style, that's probably not a great idea.

If you want to suppress lints that are enabled by default, it's probably better to do that using the `#[allow(clippy::some_lint)]` syntax in the source file, since that gives you a chance to add a comment explaining your reasoning.

The main goal of this tool is to make it easier to enable additional clippy lints, that improve code maintainability or safety (i.e. `clippy::cast_possible_truncation`).

**I have ~~complaints~~ suggestions!**

Please [file a GitHub issue][github-issue] if you have ideas that could make this tool better.


[github-issue]: https://github.com/ericseppanen/cargo-cranky/issues
[clippy]: https://github.com/rust-lang/rust-clippy#readme
[clippy-docs]: https://rust-lang.github.io/rust-clippy/stable/index.html
[cargo-lints]: https://doc.rust-lang.org/cargo/reference/lints.html
