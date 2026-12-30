# human-lsp

A CLI and stdio language server that check how easy source code is for a person to read. It supports Dart and Flutter, JavaScript, TypeScript, Python, Rust and other languages (see `src/languages.rs` for the file extensions).

The analyzer reads text as it is written: physical rows, real indentation and line breaks. It does not build a syntax tree, does not need a parser or the Dart SDK, and never changes files.

The rules are heuristics. They can miss a construct or mistake a continued expression for nesting. A clean report does not prove that syntax, types or behavior are correct. For Dart and Flutter, run `dart analyze` and the project tests (`dart test` or `flutter test`) separately.

## Install

Build from source with Rust 1.88 or newer:

```sh
cargo install --locked --git https://github.com/arxdeus/human-lsp
```

Prebuilt macOS binaries are attached to the [releases](https://github.com/arxdeus/human-lsp/releases).

## Usage

```sh
human-lsp check lib
human-lsp check --format json lib
```

`check` accepts files and directories. Without paths it scans the current directory. The JSON report contains the list of files, the configuration, the diagnostics and a separate list of `errors`. Each diagnostic has a path, rule, measurement, limit, message, suggestion, range and `fingerprint`. Rows and UTF-16 columns start at 1, and the end column is exclusive.

| Code | `check` | `gate` |
| --- | --- | --- |
| `0` | No findings | Improved without regressions, or both reports are clean |
| `1` | Findings | A regression, or no progress while findings remain |
| `2` | Failed to start or incomplete check | Failed to start or reports cannot be compared |

## Rules and settings

Limits are defined in `src/rules.rs` and the checks live in `src/checks`. A rule reports when its measurement exceeds the limit.

| Rule | Limit | What it measures |
| --- | ---: | --- |
| `nesting` | 3 | Depth of visible indentation levels |
| `visual-indent` | 16 | Distance from the left margin to the code. Tabs expand to stops every 4 columns |
| `line-width` | 100 | Width of a code row without trailing spaces, including a trailing comment |
| `visual-gap` | 2 | Consecutive blank rows between rows with content |
| `callback-nesting` | 2 | Depth of visually nested inline callbacks |
| `dense-condition` | 3 | Number of `&&`, `\|\|` and `??` on one row |
| `nested-ternary` | 1 | Number of ternary markers on one row |
| `nested-calls` | 4 | Depth of visually nested calls, for example in a Flutter widget tree |
| `statement-load` | 12 | A dense group of rows at one indentation level. A blank row can separate groups |
| `scattered-declarations` | 3 | Separate groups of declarations in one indentation region |
| `mixed-declarations` | 1 | Recognized declarations on one physical row |
| `guard-wall` | 2 | Consecutive multiline `if` statements that exit immediately |
| `guard-run` | 4 | Consecutive one-line `if` statements that exit immediately |
| `busy-switch` | 2 | Arms of one `switch` with a complex pattern, `when` or a line break before the arm separator |
| `repeated-wrapper` | 2 | Nearby repeated returns like `return Result(Status.failed);` |
| `positional-flags` | 1 | `true` and `false` literals in the positional arguments of one call |
| `mixed-contexts` | 2 | Switches between objects on adjacent rows when an earlier object returns: `user → cart → user → cart` |
| `missing-group-gap` | 1 | Adjacent declaration groups for different objects, two or more rows each, without a visual separator |
| `sparse-declarations` | 2 | Related declarations that are each separated by one blank row |
| `horizontal-nesting` | 3 | Depth of calls inside calls on one row, for example `save(normalize(parse(decode(raw))))` |
| `long-chain` | 6 | Links in one method call chain, including continuations on the next rows |
| `fragmented-helpers` | 2 | A chain of adjacent short functions where each one calls the previous one |
| `mixed-abstraction` | 1 | Rows with HTTP or JSON details between high-level calls. This is a heuristic based on familiar names, not an architecture check |
| `distant-use` | 5 | Rows from the end of a declaration to its first visible use. A group of adjacent declarations does not count as a distraction |
| `double-negative` | 0 | Negations of negative names, for example `!account.isDisabled` |
| `lookalike-names` | 1 | Local names in one scope that differ only in `I/l/1` or `O/0` |
| `echo-comment` | 0 | A comment that repeats the name of the call on the next row, for example `// Save user` before `saveUser(user)` |
| `magic-literal` | 2 | Rows within a 20-row range that use the same number above one, or the same short string key, in comparisons or calculations |
| `redundant-type` | 2 | Adjacent rows like `final User user = User();` where the constructor repeats the type |
| `nested-await` | 1 | Depth of nested awaits, for example `await save(await load())` |
| `mixed-async-style` | 0 | `await` and `.then(...)` combined in one step |
| `async-chain` | 2 | Consecutive `.then`, `.catchError`, `.whenComplete`, `.catch` and `.finally` calls in one chain |
| `async-for-each` | 0 | An explicitly async callback inside `.forEach(...)`, except `Future.forEach` |
| `await-in-batch` | 0 | List entries that start with `await` inside `Future.wait([...])` or `Promise.all([...])` |
| `async-argument-soup` | 1 | Arguments of one call that directly contain `await`. Two awaits inside one argument count once. Callback bodies are not counted |
| `null-safety-noise` | 3 | `?.`, `?[`, `??` and postfix `!` operators in one expression, including continuation rows. A flat chain with two or more `??` counts only the `??` operators if each alternative has at most one `?.` and there is no `?[` or postfix `!` |
| `flag-driven-flow` | 1 | Separate `if` statements that flip a local flag before `if (flag)` or `if (!flag)` |
| `negative-first-branch` | 3 | Code rows in `else` after an `if (!ready)` block with one or two code rows. Early exits without `else` and `else if` are not reported |
| `negated-group` | 0 | A negated group that contains another negation or mixes `&&` and `\|\|`, for example `!(isGuest \|\| !hasAccess)`. Plain `!(a && b)`, `!(a \|\| b)` and `!= null` comparisons inside the group do not count |
| `broken-pattern` | 0 | An entry that uses its neighbor's field while the others use their own: `left: r.left, right: r.right, bottom: r.left`. It needs at least three similar entries and a clear majority. A comment next to the exception removes the finding |
| `unclear-precedence` | 0 | `??` next to arithmetic, comparisons or logic without parentheses, and `&&` after `\|\|`: `size ?? 0 + margin` or `isOwner \|\| isAdmin && isActive`. `a && b \|\| c` runs in reading order and does not count. A line break next to the operator already shows the groups |
| `hidden-write` | 0 | A second value that changes in a declaration, like `final next = _value = value`, or an assignment, `++` or `--` in an `if` condition. `return _cache = value`, `??=`, cascades, loops and plain chains like `a = b = null` do not count |
| `logic-in-string` | 1 | Decisions inside one `${...}`: ternaries, `??`, `&&`, `\|\|` and closures. A nested string that contains more code adds one. Dart, Kotlin and JavaScript templates that end on the same row are checked |
| `echo-doc` | 0 | A one-row `///` or `/** */` comment where every word is already in the declaration below, for example `/// Current swipe state.` above `swipeState`. Words like "or", "if" and "null" count as information |
| `swappable-parameters` | 2 | Neighboring positional parameters of one type, for example `card(String name, String email, String phone)`. Overrides, coordinates, numbered names and known orders like `year, month, day` do not count. Dart, Java, Kotlin, TypeScript, Python and Rust signatures are checked |

Alternating independent `if` statements and actions are not a problem. Before grouping variables, check their dependencies and the order of side effects. Infer a type only where that keeps the type unchanged and agrees with the linter settings. Diagnostics suggest a direction. They never remove comments or edit code.

For example, `send(order, true, false)` does not show at the call site which flag means what. If the API supports named parameters, `send(order, notify: true, dryRun: false)` states the intent. Otherwise, name the values locally. The analyzer does not change signatures or resolve types. In particular, `repeated-wrapper` recognizes a repeated way of writing and does not prove that objects are created needlessly.

Do not replace a series of checks with a complex `switch` to silence one warning. In a checkout, for example, order validation can be separated from pricing. `gate` rejects trading deep nesting for a new problem even when the total number of findings goes down.

Settings are read from `.human-lsp.json` in the directory where the CLI starts or in the LSP workspace root. Limits are nonnegative integers and `false` disables a rule. `ignore` accepts file or directory paths relative to the root, not glob patterns. `.git`, `node_modules`, `.dart_tool`, `dist`, `build` and `coverage` are always excluded.

```json
{
  "rules": { "nesting": 4, "line-width": false },
  "ignore": ["lib/generated"]
}
```

## Workflow and gate

1. Run the project's usual autofixes and formatter. Only then save a baseline: `human-lsp check --format json lib > .human-lsp-baseline.json`. Exit code `1` is fine for a baseline. Code `2` means the check is incomplete.
2. Make a small refactoring that preserves behavior. Repeat the **same** autofix and formatting pipeline, then run the project's analysis and tests. For Dart and Flutter this can include `dart format lib`, `dart analyze` and `dart test` or `flutter test`.
3. Run `human-lsp gate --baseline .human-lsp-baseline.json lib`. The gate compares reports made with one tool version, one set of files and one configuration. It reads the final text from disk and matches diagnostics by path, rule and fingerprint, not by line number. A new or stronger finding is a regression. The gate does not run the formatter, fixes or tests itself.
4. If the findings did not improve (`unchanged`) or got worse (`regressed`), stop and do not accept the patch as a readability improvement. Do not fight the formatter for the sake of a report. Choose another refactoring or leave the code as it is. Update the baseline only after an accepted improvement.

Even semantically equivalent versions can produce different reports, because other line breaks or indentation really change what the reader sees. Compare the results of the same project pipeline, not intermediate text with a formatted baseline.

## Paired Dart examples

Run these from the repository root. In each command the first file shows the original version with findings and the second shows a more readable one. With default settings every command exits with `1` because of the first file. Checking the examples does not require Dart or Flutter.

```sh
# Nested checks and early exits
human-lsp check examples/dart/control_nested.dart examples/dart/control_guards.dart
# Nested callbacks and named handlers
human-lsp check examples/dart/callback_nested.dart examples/dart/callback_named.dart
# A deep Flutter widget tree and extracted subtrees
human-lsp check examples/dart/widgets_nested.dart examples/dart/widgets_extracted.dart
# Scattered and compressed declarations, then a named stage and separate rows
human-lsp check examples/dart/declarations_scattered.dart examples/dart/declarations_grouped.dart
# Several readability problems in one checkout
human-lsp check examples/dart/checkout_nested.dart examples/dart/checkout_readable.dart
# Loading a receipt: nested awaits and separate steps
human-lsp check examples/dart/async_compact.dart examples/dart/async_steps.dart
# Choosing a name, opening a session, validating a form and showing an account
human-lsp check examples/dart/decisions_dense.dart examples/dart/decisions_clear.dart
# A subtle copy mistake and a negated condition group
human-lsp check examples/dart/details_hidden.dart examples/dart/details_clear.dart
# A lost fee, a hidden write and logic inside a string
human-lsp check examples/dart/cart_subtle.dart examples/dart/cart_plain.dart
# Swapped arguments and a comment that repeats the name
human-lsp check examples/dart/contact_swapped.dart examples/dart/contact_named.dart
```

`dart run examples/dart/checkout_compare.dart` compares both checkout versions in nine scenarios. In the new version `checkoutOrder` separates order validation from pricing. The checks run in priority order and the reasons for rejection are returned directly, without an object full of zero totals. Zero findings alone do not mean that code reads better.

### Removing four findings without reordering actions

In `decisions_dense.dart` each of the four findings belongs to a separate function. In `decisions_clear.dart`:

- `title` names the deeply nested value and keeps the fallbacks to the right of `??`, so they are evaluated only when needed.
- `openSession` waits for the identifier, then for the token, and only then calls `connect`. `await connect(await readId(), await readToken())` produces one `async-argument-soup` finding instead of a second one from `nested-await`.
- `submit` evaluates both fields before deciding. This matters when the second step must not be skipped after the first one fails.
- `showAccount` puts the main path first, keeps both branches and adds no new exits.

### Subtle differences and negated groups

In `details_hidden.dart` the `bottom` field is computed from `source.top`. That is a copy mistake, so `details_clear.dart` intentionally changes the result of `scale`. `canOpen` returns the same value in both files. `broken-pattern` does not prove a mistake. If the difference is intended, explain it in a short comment.

### Precedence, hidden writes and logic in strings

In `cart_subtle.dart` the service fee disappears when there is a delivery fee. `deliveryFee ?? 0 + serviceFee` reads like a sum but means `deliveryFee ?? (0 + serviceFee)`. Parentheses alone would fix the total, and `cart_plain.dart` also names the delivery fee:

```diff
- final total = _total = subtotal + (deliveryFee ?? 0 + serviceFee);
- return total;
+ final delivery = deliveryFee ?? 0;
+ _total = subtotal + delivery + serviceFee;
+ return _total;
```

The write to `_total` gets its own row, because `final total = _total = ...` looks like one declaration and hides that the cart changes. `describe` returns the same text in both files. Editors color a string as one block, so the second version makes both decisions above it.

### Swapped arguments and repeated names

In `contact_swapped.dart` the support card shows the phone number as the email address. All three parameters are strings, so the compiler accepts any order. With named parameters in `contact_named.dart` each value is next to its meaning:

```diff
- return contactCard('Support', '+1 555 0100', 'help@example.com');
+ return contactCard(
+   name: 'Support',
+   email: 'help@example.com',
+   phone: '+1 555 0100',
+ );
```

`/// The photo URL.` above `photoUrl` adds nothing. The second version says what `null` means there.

### Async calls

The first version has to be read from the middle: get the order number, then load the receipt, and only then trim the text. In the second version the reading order matches the execution order:

```diff
- return await loadReceipt(await readOrderId()).then((text) => text.trim());
+ final orderId = await readOrderId();
+ final receipt = await loadReceipt(orderId);
+ return receipt.trim();
```

In both files these rows stay inside `try`, and `finally` waits for `closeSession()`. `dart run examples/dart/async_compare.dart` compares the call order and the result on success and on a failure at each of the three stages.

Sequential `await` statements are not a problem. Before changing a `forEach`, check whether that API waits for its callbacks. Removing `await` from a list passed to `Promise.all` or `Future.wait` can change when operations start and how errors are handled. Do not run work concurrently just to remove a warning.

## Editors

Configure the editor to start `human-lsp lsp` over stdio. The server publishes warnings when a supported document is opened or changed. For Dart, run it next to the Dart Analysis Server, not instead of it. The server does not format code or offer automatic fixes. Use the CLI to compare the final code on disk.

VS Code and Cursor need a generic LSP client extension. For example, with [Simple LSP Client](https://open-vsx.org/extension/wdomitrz/simple-lsp-client) add this to the user settings:

```json
{
  "simpleLspClient.servers": {
    "human-lsp": {
      "cmd": ["human-lsp", "lsp"],
      "filetypes": ["dart", "javascript", "typescript", "python", "rust"],
      "formatting": false
    }
  }
}
```

If the editor cannot find the command, use the absolute path to the binary.

## Development

```sh
cargo test
cargo clippy --all-targets
```

Tests that format or run Dart code are skipped without the Dart SDK. Set `REQUIRE_DART=1` to fail instead.

## License

[GNU Affero General Public License v3.0](LICENSE) (`AGPL-3.0-only`).
