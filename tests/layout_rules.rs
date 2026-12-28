//! Rules about rows, declarations, calls, guards, names and repetition.

mod common;

use common::*;
use serde_json::{Value, json};

#[test]
fn layout_follows_actual_indentation_and_wrapping() {
    assert!(rules("void run() {\n  log(1);\n}").is_empty());
    let offset = "void run() {\n                    log(1);\n}";
    assert_eq!(rules(offset), ["visual-indent"]);
    assert_eq!(rules("func()\n\n\n\nnext()"), ["visual-gap"]);
    let narrow = check_with("short()", "a.js", &json!({ "line-width": 4 }));
    assert_eq!(found(&narrow), [("line-width", 7, 1, 1)]);
}

#[test]
fn a_tall_wall_of_rows_needs_a_visual_break() {
    let mut rows: Vec<String> = (0..14).map(|index| format!("  op({index})")).collect();
    let source = |rows: &[String]| format!("def run():\n{}", rows.join("\n"));
    let wall = check_with(&source(&rows), "a.py", &Value::Null);
    assert_eq!(found(&wall), [("statement-load", 14, 2, 15)]);
    rows.insert(7, String::new());
    assert!(check_with(&source(&rows), "a.py", &Value::Null).is_empty());
}

#[test]
fn masked_text_does_not_look_like_code() {
    let source = "void show() {\n  /*\n                    if (a && b && c && d && e) {\n  */\n  print('&& || && ||');\n}";
    assert!(rules(source).is_empty());
}

#[test]
fn columns_and_ranges_use_one_based_utf16_units() {
    let source = "void run() {\n\tsend(true, false); // 😀\n}";
    let [issue] = check(source).try_into().unwrap();
    assert_eq!((issue.line, issue.column), (2, 2));
    assert_eq!((issue.end_line, issue.end_column), (2, 26));
}

#[test]
fn fingerprints_ignore_line_numbers_and_separate_repeated_rows() {
    let row = "send(true, false);\n";
    let once = check(row);
    let moved = check(&format!("start();\n\n{row}"));
    assert_eq!(once[0].fingerprint, moved[0].fingerprint);
    let twice = check(&row.repeat(2));
    assert_eq!(twice[0].fingerprint, once[0].fingerprint);
    assert_ne!(twice[1].fingerprint, once[0].fingerprint);
}

#[test]
fn declaration_runs_are_separated_by_work_not_blank_lines_or_comments() {
    let source = "void process() {
  final a = load();
  // More setup.

  var alias = a;
  use(alias);
  Map<String, List<int>>? items = loadItems();
  use(items);
  const c = 3;
  use(c);
  final String d = label();
  use(d);
}";
    let scattered = |source: &str| only(&["scattered-declarations"], source);
    assert_eq!(scattered(source), [("scattered-declarations", 4, 2, 11)]);
    assert!(scattered(&source.replace("  use(items);\n", "")).is_empty());
}

#[test]
fn sibling_blocks_do_not_share_declaration_runs() {
    let block = "  if (ready) {\n    let a = one();\n    use(a);\n    const b = two();\n  }\n";
    let source = format!("function process() {{\n{}}}", block.repeat(2));
    assert!(only(&["scattered-declarations"], &source).is_empty());
}

#[test]
fn independent_bindings_on_one_row_are_counted_without_other_commas() {
    let mixed = |source: &str| only(&["mixed-declarations"], source);
    let found = |line: usize| ("mixed-declarations", 2, line, line);
    let dart = "void process() {
  final Map<String, int> a = load<String, int>(1, 2), b = other(a);
  var (x, y) = pair(3, 4);
  final map = <String, int>{};
  int low = 0, high = 5;
  final items = <List<int>>[[1, 2]];
  const Widget(); final item = Widget();
}";
    assert_eq!(mixed(dart), [found(2), found(5)]);
    let script = "function process() {
  const {name, age} = person, [x, y] = coords;
  const mapper: Map<string, number> = new Map<string, number>();
  const result = run<Type<A, B>, C>(1, 2);
  let a = x < y, b = 2;
  const message = \"let x = 1, y = 2\"; // var x = 1, y = 2;
  for (let i = 0, j = 1; i < j; i++) step();
  let first = 1; const second = 2;
}";
    assert_eq!(mixed(script), [found(2), found(5), found(8)]);
    assert_eq!(
        mixed("let first = load(), second = load(first);"),
        [found(1)]
    );
    assert!(mixed("let first = load(),\n    second = load(first);").is_empty());
    assert_eq!(
        mixed("let a = load(),\n    b = load(a), c = load(b);"),
        [found(2)]
    );
    assert!(mixed("const a = load(\n  { x: 1, y: 2 }, z\n);").is_empty());
}

#[test]
fn declaration_examples_distinguish_clutter_from_adjacent_bindings() {
    let scattered = rules(&example("declarations_scattered"));
    assert_eq!(scattered, ["scattered-declarations", "mixed-declarations"]);
    assert!(rules(&example("declarations_grouped")).is_empty());
}

#[test]
fn horizontal_depth_counts_the_deepest_path_on_each_row() {
    let nesting = |source: &str| only(&["horizontal-nesting"], source);
    let source = "outer(\n    a(b(c(d())), e(), f()),\n    a(b(c())),\n  );";
    assert_eq!(nesting(source), [("horizontal-nesting", 4, 2, 2)]);
    assert!(nesting("if (((a(b(c()))))) return (f(g(h())));").is_empty());
    assert!(nesting("Row(children: [Text('a'), Text('b'), Text('c'), Text('d')]);").is_empty());
}

#[test]
fn method_chains_resume_after_lambdas_and_exclude_the_factory() {
    let chain = |source: &str| only(&["long-chain"], source);
    let six = "names
    ?.map<String>((name) => name.trim().toLowerCase())
    .where((name) => name.isNotEmpty)
    .take(20).skip(1).toSet().toList()";
    assert!(chain(six).is_empty());
    let seven = format!("{six} // keep going\n    .join(\n      ',',\n    );");
    assert_eq!(chain(&seven), [("long-chain", 7, 2, 7)]);
    assert_eq!(
        chain("make().a().b().c().d().e().f().g().h();"),
        [("long-chain", 8, 1, 1)]
    );
    for source in [
        "pair(a.b().c().d().e(), f.g().h().i());",
        "x.a().b().c().d() + y.e().f().g();",
        "x..a()..b()..c()..d()..e()..f()..g();",
        "print('a(b(c(d())))'); // x.a().b().c().d().e().f().g()",
    ] {
        assert!(chain(source).is_empty(), "{source}");
    }
}

#[test]
fn widget_depth_is_visible_until_subtrees_are_named() {
    let nested = example("widgets_nested");
    let depth = check(&nested)
        .into_iter()
        .filter(|found| found.rule == "nested-calls");
    assert!(depth.map(|found| found.measure).max() >= Some(5));
    assert!(rules(&example("widgets_extracted")).is_empty());

    // Compacting the same tree trades visual depth for row width.
    let start = nested.find("  return Center(").unwrap();
    let end = start + nested[start..].find(';').unwrap() + 1;
    let row = nested[start..end]
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ");
    let compact = rules(&format!("{}  {row}{}", &nested[..start], &nested[end..]));
    assert!(compact.contains(&"line-width"));
    assert!(!compact.contains(&"nested-calls") && !compact.contains(&"nesting"));
}

#[test]
fn control_and_callback_examples_flatten_to_no_findings() {
    for (nested, readable, rule) in [
        ("control_nested", "control_guards", "nesting"),
        ("callback_nested", "callback_named", "callback-nesting"),
    ] {
        assert!(rules(&example(nested)).contains(&rule), "{nested}");
        assert!(rules(&example(readable)).is_empty(), "{readable}");
    }
}

const SHORT: &str = "if (bad) return error;\n";
const HEAVY: &str = "if (bad) {\n  return error;\n}\n";

fn guards(source: &str) -> Vec<Found> {
    only(&["guard-wall", "guard-run"], source)
}

#[test]
fn guard_shapes_have_independent_limits() {
    assert!(guards(&(SHORT.repeat(3) + HEAVY)).is_empty());
    assert!(guards(&(HEAVY.repeat(2) + &SHORT.repeat(4))).is_empty());
    let source = format!(
        "\n{}{}if (done) {{ return; }}",
        HEAVY.repeat(3),
        SHORT.repeat(4)
    );
    assert_eq!(
        guards(&source),
        [("guard-wall", 3, 2, 10), ("guard-run", 5, 11, 15)]
    );
}

#[test]
fn other_statements_interrupt_guards_but_masked_punctuation_does_not() {
    for gap in [
        "\n",
        "work();\n",
        "if (bad) { log(); return error; }\n",
        "// if (bad) return;\n",
    ] {
        let source = [&SHORT.repeat(2), gap, &SHORT.repeat(2)].concat();
        assert!(guards(&source).is_empty(), "{gap}");
    }
    let wrapped = "if (failed(')') ||\n    invalid()) {\n  return Error(\n    '};'); // )\n}";
    assert_eq!(
        guards(&(HEAVY.repeat(2) + wrapped)),
        [("guard-wall", 3, 1, 11)]
    );
}

const PATTERNS: &str = "CheckoutResult checkoutOrder(CheckoutOrder order) => switch (order) {
  CheckoutOrder(:final items) when items.isEmpty => CheckoutFailure.emptyCart,
  CheckoutOrder(hasShippingAddress: false) =>
    CheckoutFailure.missingShippingAddress,
  CheckoutOrder(discountPercent: < 0 || > 100) =>
    CheckoutFailure.invalidDiscount,
  _ => _priceCart(order.items, order.discountPercent),
};";

#[test]
fn a_pattern_switch_yields_one_warning_for_the_whole_region() {
    let switches = |source: &str| only(&["busy-switch"], source);
    assert_eq!(switches(PATTERNS), [("busy-switch", 3, 1, 8)]);
    for limit in [json!(3), json!(false)] {
        let found = check_with(PATTERNS, "a.dart", &json!({ "busy-switch": limit }));
        assert!(found.iter().all(|found| found.rule != "busy-switch"));
    }
    let plain = "final next = switch (state) {
  State.ready => run(task, () => process()),
  State.waiting => log('when (...) =>'),
  State.finished => null,
  State.failed => fail(),
};";
    assert!(switches(plain).is_empty());
    let two = "final next = switch (state) {
  Ready(:final task) => run(task),
  Waiting(:final id) => wait(id),
  _ => null,
};\n";
    assert!(switches(&two.repeat(2)).is_empty());
}

#[test]
fn repeated_wrappers_exclude_results_with_a_payload() {
    let wrappers = |source: &str| only(&["repeated-wrapper"], source);
    let source = "Result validate(Order order) {
  if (order.empty) return const Result(Status.empty);
  if (order.invalid) return const Result(Status.invalid);
  if (order.expired) return const Result(Status.expired);
  return Result(Status.ok, payload: order);
}";
    assert_eq!(wrappers(source), [("repeated-wrapper", 3, 2, 4)]);
    let methods = "Result example() {\n  return const Result(Status.empty);\n}\n";
    assert!(wrappers(&methods.repeat(3)).is_empty());
}

#[test]
fn positional_booleans_differ_from_collections_and_named_arguments() {
    let flags = |source: &str| only(&["positional-flags"], source);
    let source = "send(\n  order, true,\n  false, // dry run\n);";
    assert_eq!(flags(source), [("positional-flags", 2, 1, 4)]);
    for clean in [
        "send(order, notify: true, dryRun: false);",
        "send([true, false]);",
        "send(true); send(false);",
        "return (true, false);",
        "send(encode(true), false);",
        "send(\"true, false\", true);",
        "// send(true, false);",
    ] {
        assert!(flags(clean).is_empty(), "{clean}");
    }
}

const USER: [&str; 3] = [
    "  final String name = user.name;",
    "  final id = user?.id;",
    "  final age = user.age;",
];
const PRODUCT: [&str; 2] = [
    "  final price = product.price;",
    "  final sku = product.sku;",
];

fn contexts(rows: &[&str], separator: &str) -> Vec<Found> {
    let names = ["mixed-contexts", "missing-group-gap", "sparse-declarations"];
    only(&names, &rows.join(separator))
}

#[test]
fn receiver_switches_count_only_when_a_receiver_returns() {
    let rows = [
        "void show() {",
        USER[0],
        USER[1],
        PRODUCT[0],
        USER[2],
        PRODUCT[1],
        "}",
    ];
    assert_eq!(contexts(&rows, "\n"), [("mixed-contexts", 3, 2, 6)]);
    assert!(contexts(&rows[..5], "\n").is_empty());
    assert!(contexts(&["a.run();", "b.run();", "c.run();", "d.run();"], "\n").is_empty());
}

#[test]
fn only_adjacent_substantial_groups_need_a_gap() {
    let mut rows = [USER.as_slice(), &PRODUCT].concat();
    assert_eq!(contexts(&rows, "\n"), [("missing-group-gap", 2, 1, 5)]);
    assert!(contexts(&rows[..4], "\n").is_empty());
    for separator in ["", "  // products", "  log(name);", "  final x = other.id;"] {
        rows.insert(3, separator);
        assert!(contexts(&rows, "\n").is_empty(), "{separator}");
        rows.remove(3);
    }
}

#[test]
fn sparse_declarations_share_a_family_and_single_blank_gaps() {
    assert_eq!(
        contexts(&USER, "\r\n  \r\n"),
        [("sparse-declarations", 3, 1, 5)]
    );
    for separator in ["\n", "\n\n\n", "\n// note\n"] {
        assert!(contexts(&USER, separator).is_empty(), "{separator:?}");
    }
    assert!(contexts(&[USER[0], PRODUCT[0], USER[2]], "\n\n").is_empty());
}

const HELPERS: &str = "String getName() => user.name;
String getTrimmed() => getName().trim();
String getLowercase() => getTrimmed().toLowerCase();
String getNormalized() { return getLowercase(); }";

#[test]
fn helper_chains_must_start_with_the_previous_helper() {
    let helpers = |source: &str| only(&["fragmented-helpers"], source);
    assert_eq!(helpers(HELPERS), [("fragmented-helpers", 4, 1, 4)]);
    let pair = HELPERS.lines().take(2).collect::<Vec<_>>().join("\n");
    for rest in [
        "",
        "String getEmail() => user.email;\nString getPhone() => user.phone;",
        "// String getLowercase() => getTrimmed();",
        "final separator = 1;\nString next() => getTrimmed();",
    ] {
        assert!(helpers(&format!("{pair}\n{rest}")).is_empty(), "{rest}");
    }
}

#[test]
fn transport_steps_count_between_application_operations() {
    let stages = |source: &str| only(&["mixed-abstraction"], source);
    let request = "  final body = jsonEncode(order);
  final response = await http.post(url, body: body);
  final result = jsonDecode(response.body);";
    let mixed = format!("  await validateOrder();\n{request}\n  await notifyCustomer(result);");
    assert_eq!(stages(&mixed), [("mixed-abstraction", 3, 1, 5)]);
    assert!(stages(&format!("{request}\n  return Result.fromJson(result);")).is_empty());
    let separate =
        format!("  await validateOrder();\n{request}\n}}\nvoid other() {{\n  notifyCustomer(1);");
    assert!(stages(&separate).is_empty());
}

#[test]
fn names_inside_strings_count_as_uses() {
    let source = |text: &str| {
        let work = "  work();\n".repeat(6);
        format!("void run() {{\n  final name = load();\n{work}  log({text});\n}}")
    };
    for text in ["'$name'", "'${name.trim()}'", "'${a ? '' : ', ${name.b}'}'"] {
        let found = only(&["distant-use"], &source(text));
        assert_eq!(found, [("distant-use", 7, 2, 9)], "{text}");
    }
    for text in ["r'$name'", "'name'", "'$names'", "'\\$name'"] {
        assert!(only(&["distant-use"], &source(text)).is_empty(), "{text}");
    }
    let near = "void run() {\n  final a = load();\n  log('$a');\n\n\n  b();\n  b();\n  b();\n  b();\n  log(a);\n}";
    assert!(only(&["distant-use"], near).is_empty());
}

#[test]
fn distant_use_counts_rows_but_not_members_keys_or_masked_text() {
    let distant = |source: &str| only(&["distant-use"], source);
    let source = "void run() {
  final String id = read();
  // print(id);
  print('id');

  log(id: other.id);
  print(idSuffix);
  print(id);
}";
    assert_eq!(distant(source), [("distant-use", 6, 2, 8)]);
    let initializer = "void show() {
  final values = [
    read(),
    read(),
    read(),
    read(),
    read(),
  ];
  print(values);
}";
    assert!(distant(initializer).is_empty());
    let grouped = "final name = user.name;
final email = user.email;
final phone = user.phone;

final subtotal = cart.subtotal;
final discount = cart.discount;
final total = subtotal - discount;

sendReceipt(name, email, phone, total);";
    assert!(rules(grouped).is_empty());
}

#[test]
fn nested_shadowing_restores_the_outer_binding() {
    let source = "final userId = read();
if (ready) {
  final userId = other();
  print(userId);
}
wait();
print(userId);";
    let strict = check_with(source, "a.dart", &json!({ "distant-use": 0 }));
    let distances: Vec<Found> = found(&strict);
    assert_eq!(
        distances,
        [("distant-use", 6, 1, 7), ("distant-use", 1, 3, 4)]
    );
}

#[test]
fn double_negatives_use_the_last_name_and_whole_words() {
    let negatives = |source: &str| only(&["double-negative"], source).len();
    assert_eq!(negatives("if (!user.isNotVerified) return;"), 1);
    assert_eq!(negatives("if (!account.isDisabled()) return;"), 1);
    for clean in [
        "if (!user.isVerified || !notice || !isNotable) return;",
        "if (user!.isDisabled != true) return;",
        "print('!isDisabled'); // !isNotReady",
        "if (!disabled.isReady) return;",
    ] {
        assert_eq!(negatives(clean), 0, "{clean}");
    }
    let python = check_with("if not is_disabled: # !isDisabled", "a.py", &Value::Null);
    assert_eq!(found(&python), [("double-negative", 1, 1, 1)]);
}

#[test]
fn lookalike_names_need_an_exact_glyph_collision() {
    let source = "final userId = read();
final userName = read();
var userld = read();
final item0 = read();
final item1 = read();
final itemO = read();";
    let expected = [("lookalike-names", 2, 1, 3), ("lookalike-names", 2, 4, 6)];
    assert_eq!(only(&["lookalike-names"], source), expected);
}

#[test]
fn echoing_comments_differ_from_rationale_and_directives() {
    let echoes = |source: &str| only(&["echo-comment"], source);
    let source = "// Get user\nfinal user = getUser();\n// Save user\nsaveUser(user);\n// Update UI\nupdateUI();";
    let lines: Vec<usize> = echoes(source).iter().map(|found| found.2).collect();
    assert_eq!(lines, [1, 3, 5]);
    for clean in [
        "/// Get user\ngetUser();",
        "// Save user before the token expires\nsaveUser(user);",
        "// ignore: deprecated_member_use\nupdateUI();",
    ] {
        assert!(echoes(clean).is_empty(), "{clean}");
    }
}

#[test]
fn literals_recur_only_in_visible_comparisons_or_calculations() {
    let literals = |source: &str| only(&["magic-literal"], source);
    let source = "if (subtotal >= 5000) ship();
if (order.amount < 5000) charge();
if (cart.total > 5_000) notify();";
    assert_eq!(literals(source), [("magic-literal", 3, 1, 3)]);
    let status = "if (status == 'pending') waiting();\n".repeat(3);
    assert_eq!(literals(&status), [("magic-literal", 3, 1, 3)]);
    for clean in [
        "if (x > 0) run();\n",
        "// if (x > 5000) run();\n",
        "print('pending');\n",
    ] {
        assert!(literals(&clean.repeat(4)).is_empty(), "{clean}");
    }
}

#[test]
fn repeated_constructor_types_differ_from_interface_types() {
    let source = "void load() {
  final User user = User();
  final Cart cart = Cart();
  final Price price = Price();
}";
    let types = |source: &str| only(&["redundant-type"], source);
    assert_eq!(types(source), [("redundant-type", 3, 2, 4)]);
    assert!(types(&source.replace("= ", "= Mock")).is_empty());
}

#[test]
fn independent_ifs_and_actions_are_not_a_problem() {
    let source = "if (enabled) {\n  initialize();\n}\nrefresh();
if (authenticated) {\n  loadProfile();\n}\nupdateState();
if (mounted) {\n  render();\n}";
    assert!(rules(source).is_empty());
}
